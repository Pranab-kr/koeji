use koeji_core::profile::{self, Mode, Profile, Provider, Stage};
use koeji_daemon::local;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};
use tokio::{sync::Mutex, time::timeout};

static INSTALL: Mutex<()> = Mutex::const_new(());
const PARAKEET_REPO: &str = "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0";
const PROMPT: &str = "speakoflow-prompt.txt";
const CARD: &str = "https://huggingface.co/SpeakoFlow/speakoflow-mini/raw/835431771f72820251fe6c6b4b07f12b000e2647/README.md";

struct Asset {
    stage: &'static str,
    source: &'static str,
    name: &'static str,
    sha256: &'static str,
}

const ASSETS: &[Asset] = &[
    Asset {
        stage: "openwhispr",
        source: "OpenWhispr/openwhispr-text-edit-0.8b-GGUF/resolve/10d3c105d746f24f3ea7e18b151fef77ef62a39b",
        name: "openwhispr-text-edit-0.8b-v1-Q4_K_M.gguf",
        sha256: "ff8c0e370a6be9cc4e0cc7937fe2cc14a3257a657d73e72c688e6de5248733a2",
    },
    Asset {
        stage: "speakoflow",
        source: "SpeakoFlow/speakoflow-mini/resolve/835431771f72820251fe6c6b4b07f12b000e2647",
        name: "SpeakoFlow-Mini-0.8B-Q4_K_M.gguf",
        sha256: "530e0a5d4e9314e3bae2c92aecf3ab39ca48e8cfecac41372058f9fcb742329d",
    },
    Asset {
        stage: "parakeet",
        source: PARAKEET_REPO,
        name: "encoder.int8.onnx",
        sha256: "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8",
    },
    Asset {
        stage: "parakeet",
        source: PARAKEET_REPO,
        name: "decoder.int8.onnx",
        sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
    },
    Asset {
        stage: "parakeet",
        source: PARAKEET_REPO,
        name: "joiner.int8.onnx",
        sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
    },
    Asset {
        stage: "parakeet",
        source: PARAKEET_REPO,
        name: "tokens.txt",
        sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
    },
    Asset {
        stage: "whisper",
        source: "ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1",
        name: "ggml-base.bin",
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
    },
    Asset {
        stage: "qwen",
        source: "unsloth/Qwen3.5-0.8B-GGUF/resolve/6ab461498e2023f6e3c1baea90a8f0fe38ab64d0",
        name: "Qwen3.5-0.8B-Q4_K_M.gguf",
        sha256: "bd258782e35f7f458f8aced1adc053e6e92e89bc735ba3be89d38a06121dc517",
    },
    Asset {
        stage: "speakoflow",
        source: CARD,
        name: PROMPT,
        sha256: "42f35a44da18cd6f6b8c22a8d65d83ede15e4b798b71de4c3b0533ddeb3349af",
    },
];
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

fn verified(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1024 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return hex::encode(hash.finalize()) == expected,
            Ok(n) => hash.update(&buf[..n]),
            Err(_) => return false,
        }
    }
}

fn prompt(card: &str) -> Result<&str, String> {
    card.split_once("### The system prompt")
        .and_then(|(_, body)| body.split_once("```text\n"))
        .and_then(|(_, body)| body.split_once("\n```"))
        .map(|(text, _)| text)
        .ok_or_else(|| "Missing SpeakoFlow system prompt".into())
}

fn commit(file: tempfile::NamedTempFile, target: &Path, expected: &str) -> Result<(), String> {
    if !verified(file.path(), expected) {
        return Err(format!(
            "Checksum failed for {}. Retry the download.",
            target.display()
        ));
    }
    file.persist(target).map_err(|e| e.to_string())?;
    Ok(())
}

async fn install(root: &Path, names: &[&str], report: impl Fn(String)) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    for name in names {
        if !ASSETS.iter().any(|a| a.stage == *name) {
            return Err(format!("Unknown model {name}"));
        }
    }
    let mut builder = reqwest::Client::builder();
    // Accept managed HTTPS roots on systems that supply a PEM bundle.
    if let Some(path) = std::env::var_os("SSL_CERT_FILE").filter(|path| !path.is_empty()) {
        let bundle = fs::read(path).map_err(|e| format!("Cannot read SSL_CERT_FILE: {e}"))?;
        for cert in reqwest::Certificate::from_pem_bundle(&bundle).map_err(|e| e.to_string())? {
            builder = builder.add_root_certificate(cert);
        }
    }
    let client = builder
        .timeout(Duration::from_secs(900))
        .build()
        .map_err(|e| e.to_string())?;
    for asset in ASSETS.iter().filter(|a| names.contains(&a.stage)) {
        let target = root.join(asset.name);
        report(format!("Checking {}", asset.name));
        if verified(&target, asset.sha256) {
            continue;
        }
        let url = if asset.name == PROMPT {
            asset.source.to_owned()
        } else {
            format!("https://huggingface.co/{}/{}", asset.source, asset.name)
        };
        let mut response = client
            .get(url)
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| {
                format!(
                    "Could not download {}. Check access to Hugging Face and retry. {}",
                    asset.name,
                    e.without_url()
                )
            })?;
        let mut temp = tempfile::NamedTempFile::new_in(root).map_err(|e| e.to_string())?;
        let total = response
            .content_length()
            .map(|n| format!(" of {} MB", n / 1_000_000))
            .unwrap_or_default();
        let mut size = 0;
        let mut next = 0;
        while let Some(block) = response
            .chunk()
            .await
            .map_err(|_| "Download interrupted. Retry setup.")?
        {
            temp.write_all(&block).map_err(|e| e.to_string())?;
            size += block.len();
            if size >= next {
                report(format!(
                    "Downloading {} – {} MB{total}",
                    asset.name,
                    size / 1_000_000
                ));
                next = size + 4_000_000;
            }
        }
        if asset.name == PROMPT {
            let card = fs::read_to_string(temp.path()).map_err(|e| e.to_string())?;
            fs::write(temp.path(), prompt(&card)?).map_err(|e| e.to_string())?;
        }
        report(format!("Verifying {}", asset.name));
        commit(temp, &target, asset.sha256)?;
    }
    Ok(())
}

pub async fn setup(names: &[&str], report: impl Fn(String)) -> Result<(), String> {
    if names.is_empty() {
        return Ok(());
    }
    let _lock = INSTALL.try_lock().map_err(|_| "Setup already running")?;
    let root = local::root()
        .filter(|r| r.is_absolute())
        .ok_or("Choose an absolute KOEJI_LOCAL_DIR or restore your user data folder.")?;
    timeout(Duration::from_secs(3600), install(&root, names, report))
        .await
        .map_err(|_| "Local setup timed out")?
}

pub async fn prepare(profile: &Profile, report: impl Fn(String)) -> Result<(), String> {
    let names = stages(profile)?;
    for audio in [true, false] {
        let stage = if audio {
            &profile.audio
        } else {
            &profile.rewrite
        };
        if (audio || profile.mode != Mode::Raw)
            && stage.provider == Provider::Local
            && !local::worker_available(audio)
        {
            return Err(
                "Missing local inference worker. Install all three Koeji executables together."
                    .into(),
            );
        }
    }
    setup(&names, report).await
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
    fn corrupt_download_preserves_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("model");
        fs::write(&target, b"previous").unwrap();
        let hash = hex::encode(Sha256::digest(b"complete"));
        for bytes in [b"interrupted".as_slice(), b"complete"] {
            let mut file = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
            file.write_all(bytes).unwrap();
            let result = commit(file, &target, &hash);
            if bytes == b"complete" {
                result.unwrap();
                assert!(verified(&target, &hash));
            } else {
                assert!(result.is_err());
                assert_eq!(fs::read(&target).unwrap(), b"previous");
            }
        }
    }

    #[test]
    fn complete_manifest() {
        for asset in ASSETS {
            assert_eq!(asset.sha256.len(), 64);
            assert!(asset.sha256.bytes().all(|c| c.is_ascii_hexdigit()));
            assert!(
                asset
                    .source
                    .split('/')
                    .any(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            );
        }
        assert_eq!(ASSETS.iter().filter(|a| a.stage == "parakeet").count(), 4);
        assert_eq!(ASSETS.iter().filter(|a| a.stage == "speakoflow").count(), 2);
        assert_eq!(
            prompt("### The system prompt\n```text\nabc\ndef\n```").unwrap(),
            "abc\ndef"
        );
        assert!(prompt("bad").is_err());
    }

    #[tokio::test]
    #[ignore = "Downloads Whisper Base"]
    async fn clean_install_and_offline_recheck() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), &["whisper"], |s| println!("{s}"))
            .await
            .unwrap();
        install(dir.path(), &["whisper"], |s| {
            assert!(s.starts_with("Checking"))
        })
        .await
        .unwrap();
    }
}
