use koeji_core::profile::{self, Mode, Profile, Provider, Stage};
use koeji_daemon::local;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::ipc::Channel;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::Mutex,
    time::timeout,
};

const SCRIPT: &str = include_str!("../../../scripts/setup-local.py");
static INSTALL: Mutex<()> = Mutex::const_new(());
static ACTIVE: AtomicBool = AtomicBool::new(false);

struct ActiveGuard;
impl Drop for ActiveGuard {
    fn drop(&mut self) {
        ACTIVE.store(false, Ordering::Release);
    }
}

pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

// Pinned PyPI uv wheels. Verify before extracting the single executable.
#[cfg(windows)]
const WHEEL: (&str, &str) = (
    "https://files.pythonhosted.org/packages/11/0b/50e13ebc1eedb36d88524b7740f78351be33213073e3faf81ac8925d0c6e/uv-0.9.18-py3-none-win_amd64.whl",
    "c82b0e2e36b33e2146fba5f0ae6906b9679b3b5fe6a712e5d624e45e441e58e9",
);
#[cfg(target_os = "linux")]
const WHEEL: (&str, &str) = (
    "https://files.pythonhosted.org/packages/31/91/1042d0966a30e937df500daed63e1f61018714406ce4023c8a6e6d2dcf7c/uv-0.9.18-py3-none-manylinux_2_17_x86_64.manylinux2014_x86_64.whl",
    "3332188fd8d96a68e5001409a52156dced910bf1bc41ec3066534cffcd46eb68",
);

pub fn installed() -> Vec<String> {
    [
        "ggml-base.bin",
        profile::PARAKEET,
        profile::OPENWHISPR,
        profile::SPEAKOFLOW,
        profile::QWEN,
    ]
    .into_iter()
    .filter_map(|file| {
        let stage = Stage {
            model: file.into(),
            ..Stage::new(Provider::Local, true)
        };
        (local::paths(&stage, true).is_ok() || local::paths(&stage, false).is_ok())
            .then_some(stage.model)
    })
    .collect()
}

fn stages(profile: &Profile) -> Result<Vec<&'static str>, String> {
    profile.validate()?;
    let mut names = Vec::new();
    if profile.audio.provider == Provider::Local {
        names.push(if profile.audio.model == profile::PARAKEET {
            "parakeet"
        } else {
            "whisper"
        });
    }
    if profile.mode != Mode::Raw && profile.rewrite.provider == Provider::Local {
        names.push(
            profile::REWRITERS
                .iter()
                .find(|row| row.2 == profile.rewrite.model)
                .ok_or("Unknown rewrite model")?
                .0,
        );
    }
    Ok(names)
}

fn extract_uv(bytes: &[u8], root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let checksum: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if checksum != WHEEL.1 {
        return Err("Installer checksum mismatch".into());
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let name = if cfg!(windows) { "uv.exe" } else { "uv" };
    let mut executable = archive.by_name(&format!("uv-0.9.18.data/scripts/{name}"))?;
    let mut out = tempfile::NamedTempFile::new_in(root)?;
    std::io::copy(&mut executable, &mut out)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        out.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    let path = root.join(name);
    out.persist(&path)?;
    Ok(path)
}

async fn bootstrap(root: &Path) -> Result<PathBuf, String> {
    if !cfg!(target_arch = "x86_64") {
        return Err("Automatic setup requires an x64 build.".into());
    }
    let bytes = reqwest::Client::new()
        .get(WHEEL.0)
        .timeout(Duration::from_secs(180))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| "Could not download uv from PyPI. Check your connection and retry.")?
        .bytes()
        .await
        .map_err(|_| "Installer download interrupted. Retry setup.")?;
    let dir = root.to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        extract_uv(&bytes, &dir).map_err(|e| format!("Could not install uv: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    for name in koeji_daemon::provider::SERVICES {
        cmd.env_remove(format!("{}_API_KEY", name.to_uppercase()));
    }
    cmd
}

// A probe uses only the existing environment. Exit 42 asks Rust to provision
// missing packages. Installed models can be verified entirely offline.
async fn run_script(
    root: &Path,
    names: &[&str],
    uv: Option<&Path>,
    report: &impl Fn(String),
) -> Result<bool, String> {
    let mut cmd = command(&local::interpreter(root));
    cmd.args(["-I", "-u", "-c", SCRIPT, "--root"])
        .arg(root)
        .args(names)
        .stdout(Stdio::piped());
    if let Some(uv) = uv {
        cmd.arg("--uv").arg(uv);
    } else {
        cmd.arg("--probe");
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(_) if uv.is_none() => return Ok(false),
        Err(e) => return Err(format!("Could not start local Python: {e}")),
    };
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut error = None;
    while let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
        if let Some(reason) = line.strip_prefix("ERROR: ") {
            error = Some(reason.to_string());
        } else {
            report(line);
        }
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    if status.success() {
        return Ok(true);
    }
    if uv.is_none() && (status.code() == Some(42) || error.is_none()) {
        return Ok(false);
    }
    Err(error
        .unwrap_or_else(|| "Local Python failed. Check available disk space and retry.".into()))
}

async fn install(root: &Path, names: &[&str], report: impl Fn(String)) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| format!("Cannot create {}: {e}", root.display()))?;
    report("Checking local files…".into());
    if local::interpreter(root).is_file() && run_script(root, names, None, &report).await? {
        return Ok(());
    }
    report("Downloading the Python installer (uv)…".into());
    let uv = bootstrap(root).await?;
    // Adding a second stage should leave a working interpreter in place.
    if !command(&local::interpreter(root))
        .args(["-I", "-c", "pass"])
        .status()
        .await
        .is_ok_and(|s| s.success())
    {
        report("Preparing Python 3.11…".into());
        let status = command(&uv)
            .args([
                "venv",
                "--no-config",
                "--allow-existing",
                "--managed-python",
                "--python",
                "3.11",
            ])
            .arg(root.join("venv"))
            .status()
            .await
            .map_err(|e| format!("Cannot start uv: {e}"))?;
        if !status.success() {
            return Err("Could not prepare Python 3.11. Check access to GitHub and free disk space, then retry.".into());
        }
    }
    run_script(root, names, Some(&uv), &report).await?;
    Ok(())
}

pub async fn prepare(profile: &Profile, progress: Channel<String>) -> Result<(), String> {
    let names = stages(profile)?;
    if names.is_empty() {
        return Ok(());
    }
    let _lock = INSTALL
        .try_lock()
        .map_err(|_| "Local setup is already running.")?;
    ACTIVE.store(true, Ordering::Release);
    let _active = ActiveGuard;
    let root = local::root()
        .filter(|p| p.is_absolute())
        .ok_or("Choose an absolute KOEJI_LOCAL_DIR or restore your user data folder.")?;
    timeout(
        Duration::from_secs(3600),
        install(&root, &names, |message| {
            let _ = progress.send(message);
        }),
    )
    .await
    .map_err(|_| "Local setup timed out. Check your connection and retry.")?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_validated_models_are_installed() {
        let mut p = Profile::default();
        assert!(stages(&p).unwrap().is_empty());
        p.set_mode(Mode::Clean);
        assert_eq!(stages(&p).unwrap(), ["openwhispr"]);
        p.audio = Stage::new(Provider::Local, true);
        p.rewrite.model = profile::SPEAKOFLOW.into();
        assert_eq!(stages(&p).unwrap(), ["whisper", "speakoflow"]);
        p.audio.model = profile::PARAKEET.into();
        p.set_mode(Mode::Custom);
        assert_eq!(stages(&p).unwrap(), ["parakeet", "qwen"]);
        p.mode = Mode::Raw;
        assert_eq!(stages(&p).unwrap(), ["parakeet"]);
        p.audio.model = "--root".into();
        assert!(stages(&p).is_err());
    }

    #[test]
    fn rejects_corrupt_installer() {
        assert!(extract_uv(b"bad download", Path::new(".")).is_err());
    }

    #[test]
    fn active_guard_clears_flag_on_drop() {
        assert!(!active());
        {
            ACTIVE.store(true, Ordering::Release);
            let _guard = ActiveGuard;
            assert!(active());
        }
        assert!(!active());
    }

    #[test]
    #[ignore = "Downloads uv, Python and Whisper in a temporary folder"]
    fn clean_install_and_offline_recheck() {
        let dir = tempfile::tempdir().unwrap();
        tauri::async_runtime::block_on(async {
            install(dir.path(), &["whisper"], |s| println!("{s}"))
                .await
                .unwrap();
            assert!(
                run_script(dir.path(), &["whisper"], None, &|s| println!("{s}"))
                    .await
                    .unwrap()
            );
        });
    }
}
