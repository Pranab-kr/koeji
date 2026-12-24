#![cfg_attr(windows, windows_subsystem = "windows")]
mod desktop;
mod installer;
mod settings;
mod system;
use koeji_core::{Command, ipc};
use serde_json::{Value, json};
use std::{
    process::ExitCode,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{
    AppHandle, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder,
    menu::MenuBuilder,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

#[derive(Default)]
struct Notice(Mutex<String>);

#[derive(Default)]
struct Opening(AtomicBool);

struct OpeningGuard(AppHandle);
impl Drop for OpeningGuard {
    fn drop(&mut self) {
        self.0.state::<Opening>().0.store(false, Ordering::Release);
    }
}

fn focus(window: &WebviewWindow) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

fn open(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        focus(&w);
        return;
    }
    if app
        .state::<Opening>()
        .0
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let app = app.clone();
    // Create the WebView2 window off the event loop thread to avoid a Windows deadlock.
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = OpeningGuard(app.clone());
        let Some(config) = app.config().app.windows.first().cloned() else {
            return;
        };
        for attempt in 0..2 {
            if let Some(w) = app.get_webview_window("main") {
                focus(&w);
                return;
            }
            if let Ok(builder) = WebviewWindowBuilder::from_config(&app, &config)
                && let Ok(w) = builder.build()
            {
                focus(&w);
                return;
            }
            if attempt == 0 {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    });
}
fn dispatch(app: &AppHandle, id: &str) {
    if id == "open" {
        open(app);
        return;
    }
    if let Some(cmd) = Command::parse(id) {
        let app = app.clone();
        std::thread::spawn(move || {
            let result = ipc::send(cmd);
            if cmd == Command::Quit && (result.is_ok() || ipc::send(Command::Status).is_err()) {
                app.exit(0);
            }
        });
    }
}
#[tauri::command]
async fn control(action: String, app: AppHandle) -> Result<Value, String> {
    let cmd = Command::parse(&action).ok_or("Unknown action")?;
    if cmd == Command::Quit {
        dispatch(&app, "quit");
        return Ok(Value::Null);
    }
    let notice = app.state::<Notice>().0.lock().unwrap().clone();
    let binding = app.state::<shortcuts::Binding>().description();
    let s = tauri::async_runtime::spawn_blocking(move || ipc::send(cmd))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| {
            if notice.is_empty() {
                e.to_string()
            } else {
                notice.clone()
            }
        })?;
    Ok(
        json!({"label":s.state.label(),"state":format!("{:?}",s.state),"busy":s.state.busy(),"level":s.level,"sim":s.simulated,"notice":notice,"binding":binding}),
    )
}

mod shortcuts;

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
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
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open(app)))
        .manage(Notice::default())
        .manage(Opening::default())
        .manage(shortcuts::Binding::default())
        .invoke_handler(tauri::generate_handler![
            control,
            settings::load,
            settings::save,
            settings::history,
            settings::preview_rules,
            settings::remove_key,
            settings::save_rules,
            shortcuts::capture_shortcut,
            shortcuts::set_shortcut,
            system::diagnostics,
            system::open_guide,
            settings::models
        ])
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                shortcuts::capture_shortcut(window.app_handle().clone(), false);
                if installer::active() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            tauri::WindowEvent::Destroyed => {
                shortcuts::capture_shortcut(window.app_handle().clone(), false);
            }
            _ => {}
        })
        .setup(move |app| {
            let menu = MenuBuilder::new(app)
                .text("open", "Open Koeji")
                .separator()
                .text("toggle", "Start / stop dictation")
                .text("cancel", "Cancel dictation")
                .text("copy-last", "Copy last transcript")
                .separator()
                .text("quit", "Quit Koeji")
                .build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Koeji")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| dispatch(app, event.id().as_ref()))
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        open(tray.app_handle())
                    }
                })
                .build(app)?;
            shortcuts::setup(app, &args)?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                if ipc::send(Command::Status).is_ok() {
                    return;
                }
                match koeji_daemon::run(args, false) {
                    Ok(()) => handle.exit(0),
                    Err(e) => {
                        *handle.state::<Notice>().0.lock().unwrap() = e.to_string();
                        open(&handle);
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Cannot launch Koeji")
        .run(|_app, event| {
            if let RunEvent::ExitRequested { api, code, .. } = event
                && code.is_none()
            {
                api.prevent_exit();
            }
        });
    ExitCode::SUCCESS
}
