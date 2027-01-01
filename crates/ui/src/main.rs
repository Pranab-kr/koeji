#![cfg_attr(windows, windows_subsystem = "windows")]
mod dashboard;
mod desktop;
mod installer;
mod settings;
mod shortcuts;
mod system;
mod tray;
mod updates;
use gpui::{App, AppContext, Bounds, QuitMode, WindowBounds, WindowOptions, px, size};
use koeji_core::{Command, ipc};
use std::{
    cell::{Cell, RefCell},
    process::ExitCode,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

type Sender = async_channel::Sender<Event>;

enum Event {
    Open,
    Control(Command),
    Error(String),
    Exit,
}

#[derive(Clone)]
struct Session {
    tx: Sender,
    wake: async_channel::Sender<()>,
    updates: async_channel::Receiver<()>,
    binding: Rc<RefCell<shortcuts::Binding>>,
    capturing: Arc<AtomicBool>,
    notice: Rc<RefCell<String>>,
    release: Rc<RefCell<updates::Status>>,
    simulated: bool,
    setup_pending: Rc<Cell<bool>>,
}

fn check_setup(args: &[String]) -> bool {
    // Explicit CLI overrides can differ from the profile the dashboard edits.
    !args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--simulate" | "--local" | "--model" | "--clean" | "--clean-model" | "--rewriter"
        )
    })
}

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(f)
}

// A second launch only requests activation. No command or user data is exchanged.
fn first_instance(tx: Sender) -> std::io::Result<bool> {
    use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Stream, prelude::*};
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    std::env::var_os(if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "XDG_RUNTIME_DIR"
    })
    .hash(&mut hash);
    let socket = format!("app.koeji.dashboard.{}", hash.finish());
    let name = socket.to_ns_name::<GenericNamespaced>()?;
    if Stream::connect(name.clone()).is_ok() {
        return Ok(false);
    }
    let listener = ListenerOptions::new().name(name).create_sync()?;
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if conn.is_err() || tx.try_send(Event::Open).is_err() {
                break;
            }
        }
    });
    Ok(true)
}

fn open(session: Session, cx: &mut App) {
    if let Some(window) = cx.windows().first().copied() {
        let _ = window.update(cx, |_, w, _| w.activate_window());
        return;
    }
    let bounds = Bounds::centered(None, size(px(1040.), px(740.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(780.), px(560.))),
        app_id: Some("app.koeji.desktop".into()),
        icon: Some(Arc::new(tray::icon())),
        ..Default::default()
    };
    let opening = cx.open_window(options, move |window, cx| {
        window.set_window_title("Koeji");
        let view = cx.new(|cx| dashboard::Dashboard::new(session, window, cx));
        cx.new(|cx| gpui_component::Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(e) = opening.await {
            eprintln!("Cannot open dashboard: {e}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn launch(args: Vec<String>) -> std::io::Result<()> {
    let (tx, rx) = async_channel::unbounded();
    if !first_instance(tx.clone())? {
        return Ok(());
    }
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(gpui_kit_assets::AllAssets)
        .run(move |cx| {
            gpui_component::init(cx);
            let (wake, updates) = async_channel::bounded(1);
            let session = Session {
                wake,
                updates,
                tx: tx.clone(),
                binding: Rc::new(RefCell::new(shortcuts::Binding::new(&args))),
                capturing: Arc::default(),
                notice: Rc::default(),
                release: Rc::default(),
                simulated: args.iter().any(|a| a == "--simulate"),
                setup_pending: Rc::new(Cell::new(check_setup(&args))),
            };
            let capture = session.capturing.clone();
            let hotkey = tx.clone();
            global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
                move |e: global_hotkey::GlobalHotKeyEvent| {
                    if e.state == global_hotkey::HotKeyState::Pressed
                        && !capture.load(Ordering::Acquire)
                    {
                        let _ = hotkey.try_send(Event::Control(Command::Toggle));
                    }
                },
            ));
            let tray = tray::start(tx.clone());
            updates::start(session.clone(), cx);
            open(session.clone(), cx);
            std::thread::spawn(move || {
                if ipc::send(Command::Status).is_err() {
                    let _ = tx.try_send(match koeji_daemon::run(args, false) {
                        Ok(()) => Event::Exit,
                        Err(e) => Event::Error(e.to_string()),
                    });
                }
            });
            cx.spawn(async move |cx| {
                let _tray = tray;
                while let Ok(event) = rx.recv().await {
                    match event {
                        // A tray click or hotkey during setup must not record with the
                        // default cloud provider before the user has made a choice.
                        Event::Control(Command::Toggle) if session.setup_pending.get() => {
                            cx.update(|cx| open(session.clone(), cx))
                        }
                        Event::Open => cx.update(|cx| open(session.clone(), cx)),
                        Event::Exit => {
                            cx.update(|cx| cx.quit());
                            break;
                        }
                        Event::Error(e) => {
                            *session.notice.borrow_mut() = e;
                            cx.update(|cx| open(session.clone(), cx));
                        }
                        Event::Control(cmd) => {
                            let result = cx
                                .background_executor()
                                .spawn(async move { ipc::send(cmd) })
                                .await;
                            if cmd == Command::Quit {
                                cx.update(|cx| cx.quit());
                                break;
                            }
                            if let Err(e) = result {
                                *session.notice.borrow_mut() = e.to_string();
                            }
                            let _ = session.wake.try_send(());
                        }
                    }
                }
            })
            .detach();
        });
    Ok(())
}
fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if args.first().is_some_and(|arg| arg != "--pill") {
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        // A GUI executable has no console by default. Reuse the caller's
        // console for CLI commands while preserving redirected handles.
        unsafe {
            if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            println!("Koeji {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--setup") => {
            let names: Vec<_> = args[1..].iter().map(String::as_str).collect();
            if names.is_empty() {
                eprintln!("Choose whisper, parakeet, openwhispr, speakoflow or qwen");
                return ExitCode::FAILURE;
            }
            return match block_on(installer::setup(&names, |s| println!("{s}"))) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            };
        }
        Some("--pill") => {
            desktop::run();
            return ExitCode::SUCCESS;
        }
        Some("--daemon" | "--list-mics" | "--set-key" | "--help") => {
            if args[0] == "--daemon" {
                args.remove(0);
            }
            return match koeji_daemon::run(args, true) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            };
        }
        Some(s) if !s.starts_with("--") => return koeji_cli::run(),
        _ => {}
    }
    match launch(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[test]
fn setup_respects_provider_overrides() {
    assert!(check_setup(&[]));
    assert!(check_setup(&["--mic".into(), "USB".into()]));
    for arg in [
        "--simulate",
        "--local",
        "--model",
        "--clean",
        "--clean-model",
        "--rewriter",
    ] {
        assert!(!check_setup(&[arg.into()]));
    }
}

#[cfg(all(test, windows))]
#[test]
fn dashboard_icon_loads_at_taskbar_and_title_bar_sizes() {
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{IMAGE_ICON, LR_SHARED, LoadImageW},
    };
    // GPUI uses the first icon group in the application module on Windows.
    for size in [16, 32] {
        let icon = unsafe {
            LoadImageW(
                GetModuleHandleW(std::ptr::null()),
                std::ptr::without_provenance(1),
                IMAGE_ICON,
                size,
                size,
                LR_SHARED,
            )
        };
        assert!(!icon.is_null(), "missing {size}px Koeji icon");
    }
}
