//! Run inside a disposable graphical session. The simulator replaces clipboard text.
#[path = "../../../tests/support/meeting.rs"]
mod meeting;

use gpui::{prelude::*, *};
use gpui_component::{
    Root,
    input::{Textarea, TextareaState},
};
use std::{
    path::PathBuf,
    process::{Child, Command, ExitCode},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

struct Editor {
    input: Entity<TextareaState>,
    state: Arc<Mutex<(bool, String)>>,
}
impl Render for Editor {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        *self.state.lock().unwrap() = (
            w.is_window_active(),
            self.input.read(cx).value().to_string(),
        );
        w.request_animation_frame();
        div()
            .p_4()
            .bg(white())
            .size_full()
            .child("Koeji test editor · keep this field focused")
            .child(Textarea::new(&self.input).h(px(160.)))
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn wait(seconds: u64, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while !ready() {
        assert!(
            Instant::now() < until,
            "timed out waiting for desktop or daemon"
        );
        std::thread::sleep(Duration::from_millis(75));
    }
}

#[cfg(target_os = "linux")]
fn selection() -> Vec<u8> {
    Command::new("xclip")
        .args(["-selection", "clipboard", "-out"])
        .output()
        .unwrap()
        .stdout
}

#[cfg(target_os = "linux")]
fn set_selection(text: &[u8]) {
    use std::io::Write;
    let mut clip = Command::new("xclip")
        .args(["-selection", "clipboard"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    clip.stdin.take().unwrap().write_all(text).unwrap();
    assert!(clip.wait().unwrap().success());
}

fn test_editor(state: Arc<Mutex<(bool, String)>>, models: Vec<String>) {
    let bin = PathBuf::from(std::env::var_os("KOEJI_BIN_DIR").unwrap_or_else(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .as_os_str()
            .into()
    }));
    let app = bin.join(format!("koeji{}", std::env::consts::EXE_SUFFIX));
    let cli = |cmd: &str| {
        let output = Command::new(&app).arg(cmd).output().unwrap();
        if cmd != "status" && !output.status.success() {
            eprintln!(
                "koeji {cmd} failed with {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    assert!(
        koeji_core::ipc::send(koeji_core::Command::Status).is_err(),
        "close the existing daemon first"
    );
    let simulated = models.is_empty();
    let mut cmd = Command::new(&app);
    cmd.arg("--daemon");
    if simulated {
        cmd.arg("--simulate");
    } else {
        if std::env::var_os("KOEJI_LOCAL_DIR").is_none() {
            cmd.env("KOEJI_LOCAL_DIR", koeji_daemon::local::root().unwrap());
        }
        cmd.args(["--local", &models[0], "--rewriter", &models[1]]);
    }
    let mut daemon = Process(cmd.spawn().unwrap());
    wait(20, || {
        assert!(daemon.0.try_wait().unwrap().is_none());
        cli("status") == "Idle" && state.lock().unwrap().0
    });
    let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
    pause(500);
    assert_eq!(cli("start"), "Recording");
    if simulated {
        pause(750);
    } else {
        println!("Speak for two seconds to test cancellation.");
        pause(3000);
        assert_eq!(cli("stop"), "Transcribing");
        pause(200);
    }
    assert_eq!(cli("cancel"), "Idle");
    pause(1200);
    assert!(state.lock().unwrap().0, "pill stole focus");
    if simulated {
        #[cfg(target_os = "linux")]
        set_selection(b"previous");
        assert_eq!(cli("start"), "Recording");
        #[cfg(target_os = "linux")]
        wait(15, || {
            Command::new("xdotool")
                .args(["search", "--name", "Koeji pill"])
                .output()
                .unwrap()
                .status
                .success()
        });
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            let title: Vec<_> = "Koeji pill\0".encode_utf16().collect();
            wait(15, || unsafe {
                let h = FindWindowW(std::ptr::null(), title.as_ptr());
                !h.is_null() && SendMessageW(h, WM_MOUSEACTIVATE, 0, 0) == MA_NOACTIVATE as isize
            });
        }
        assert_eq!(cli("stop"), "Ready");
        for n in 1..=2 {
            assert!(state.lock().unwrap().0);
            assert_eq!(cli("retry"), "Sent");
            wait(8, || {
                state.lock().unwrap().1 == koeji_core::SAMPLE.repeat(n)
            });
            #[cfg(target_os = "linux")]
            if n == 1 {
                wait(6, || selection() == b"previous");
            } else {
                set_selection(b"newer");
                pause(1000);
                assert_eq!(selection(), b"newer");
            }
        }
        assert_eq!(cli("cancel"), "Idle");
        assert_eq!(cli("copy-last"), "Copied");
        #[cfg(target_os = "linux")]
        assert_eq!(selection(), koeji_core::SAMPLE.as_bytes());
    } else {
        assert_eq!(cli("start"), "Recording");
        println!("Say ‘Please schedule a meeting for Wednesday at ten in the morning.’");
        pause(7500);
        assert_eq!(cli("stop"), "Transcribing");
        wait(370, || {
            !matches!(cli("status").as_str(), "Transcribing" | "Cleaning")
        });
        let rows = koeji_core::history::History::open(false)
            .unwrap()
            .search("")
            .unwrap();
        assert_eq!(rows.len(), 1);
        let entry = &rows[0];
        assert!(entry.details.matches("Local /").count() >= 2);
        wait(6, || {
            state.lock().unwrap().1.replace("\r\n", "\n") == entry.text.replace("\r\n", "\n")
        });
        for text in [&entry.raw, &entry.text] {
            assert!(
                meeting::preserves_meeting(text),
                "missing or changed appointment in {text:?}"
            );
        }
    }
    assert_eq!(cli("quit"), "Idle");
    wait(8, || daemon.0.try_wait().unwrap().is_some());
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mode = args.next();
    if mode.as_deref() != Some("--isolated") {
        let models: Vec<_> = args.collect();
        let live = mode.as_deref() == Some("--live") && models.len() == 2;
        let simulated = mode.as_deref() == Some("--simulate") && models.is_empty();
        assert!(
            live || simulated,
            "use --simulate or --live whisper|parakeet openwhispr|qwen|speakoflow"
        );
        #[cfg(target_os = "linux")]
        if simulated {
            assert!(
                std::env::var_os("XAUTHORITY").is_some()
                    && std::env::var("CI").as_deref() == Ok("true"),
                "use CI=true xvfb-run -a"
            );
        }
        let tmp = tempfile::tempdir().unwrap();
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        if live {
            cmd.env("KOEJI_LOCAL_DIR", koeji_daemon::local::root().unwrap());
        }
        #[cfg(target_os = "linux")]
        let _wm = simulated.then(|| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
            cmd.env("XDG_RUNTIME_DIR", tmp.path())
                .env_remove("WAYLAND_DISPLAY");
            Process(Command::new("openbox").spawn().unwrap())
        });
        let result = cmd
            .arg("--isolated")
            .args(models)
            .env("XDG_DATA_HOME", tmp.path())
            .env("LOCALAPPDATA", tmp.path())
            .status()
            .unwrap();
        return if result.success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let models = args.collect::<Vec<_>>();
    let success = Arc::new(AtomicBool::new(false));
    let passed = success.clone();
    gpui_platform::application()
        .with_assets(gpui_kit_assets::Assets)
        .run(move |cx| {
            gpui_component::init(cx);
            let state = Arc::new(Mutex::new((false, String::new())));
            let shared = state.clone();
            let opening = cx.open_window(WindowOptions::default(), move |w, cx| {
                w.set_window_title("Koeji smoke editor");
                let input = cx.new(|cx| TextareaState::new(w, cx));
                input.update(cx, |field, cx| field.focus(w, cx));
                let view = cx.new(|_| Editor {
                    input,
                    state: shared,
                });
                cx.new(|cx| Root::new(view, w, cx))
            });
            let (tx, rx) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let ok = std::panic::catch_unwind(|| test_editor(state, models)).is_ok();
                let _ = tx.send_blocking(ok);
            });
            cx.spawn(async move |cx| {
                opening.await.expect("editor");
                passed.store(rx.recv().await.unwrap_or(false), Ordering::Release);
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    if success.load(Ordering::Acquire) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
