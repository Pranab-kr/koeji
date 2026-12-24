use crate::{dispatch, settings};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

#[derive(Default)]
pub struct Binding {
    capturing: std::sync::atomic::AtomicBool,
    active: Mutex<Option<Shortcut>>,
    label: Mutex<String>,
}
impl Binding {
    pub fn description(&self) -> String {
        self.label.lock().unwrap().clone()
    }
}

#[tauri::command]
pub fn capture_shortcut(app: AppHandle, enabled: bool) {
    app.state::<Binding>()
        .capturing
        .store(enabled, std::sync::atomic::Ordering::Relaxed);
}
fn activate(app: &AppHandle) {
    if !app
        .state::<Binding>()
        .capturing
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        dispatch(app, "toggle");
    }
}

pub fn parse(value: &str) -> Result<Shortcut, String> {
    let key = value
        .parse::<Shortcut>()
        .map_err(|_| "Choose a supported key combination")?;
    if key.mods.is_empty() {
        return Err("Include Ctrl, Alt, Shift or Super".into());
    }
    if ["Ctrl+V", "Ctrl+Shift+V", "Shift+Insert"]
        .iter()
        .any(|s| s.parse::<Shortcut>().ok() == Some(key))
    {
        return Err("Choose a different combination. This shortcut is used for pasting.".into());
    }
    Ok(key)
}

pub fn setup(app: &tauri::App, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if settings::wayland() {
        *app.state::<Binding>().label.lock().unwrap() =
            "Set your shortcut in Settings → Recording".into();
        return Ok(());
    }
    app.handle()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
    let db = koeji_core::history::History::open(args.iter().any(|a| a == "--simulate"))?;
    let key = args
        .windows(2)
        .rfind(|a| a[0] == "--hotkey")
        .map(|a| a[1].clone())
        .unwrap_or_else(|| settings::shortcut(&db));
    if let Err(e) = apply(app.handle(), &key) {
        *app.state::<Binding>().label.lock().unwrap() = e;
    }
    Ok(())
}

#[tauri::command]
pub async fn set_shortcut(app: AppHandle, sim: bool, value: String) -> Result<(), String> {
    if settings::wayland() {
        return Err("Set this shortcut in your compositor.".into());
    }
    let db = koeji_core::history::History::open(sim).map_err(|e| e.to_string())?;
    let previous = app.state::<Binding>().description();
    apply(&app, &value)?;
    if let Err(e) = db.set("shortcut", &value) {
        let _ = apply(&app, &previous);
        return Err(e.to_string());
    }
    Ok(())
}

fn apply(app: &AppHandle, value: &str) -> Result<(), String> {
    let key = parse(value)?;
    let binding = app.state::<Binding>();
    let mut active = binding.active.lock().unwrap();
    if *active == Some(key) {
        return Ok(());
    }
    let global = app.global_shortcut();
    global
        .on_shortcut(key, |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                activate(app)
            }
        })
        .map_err(|_| format!("{value} is unavailable. Choose another shortcut in Settings."))?;
    if let Some(old) = *active
        && global.unregister(old).is_err()
    {
        let _ = global.unregister(key);
        return Err("Could not release previous shortcut".into());
    }
    *active = Some(key);
    *binding.label.lock().unwrap() = value.into();
    Ok(())
}

#[test]
fn custom_bindings() {
    for s in ["Ctrl+Alt+K", "Shift+F8", "Ctrl+Space", "Super+Alt+9"] {
        assert!(parse(s).is_ok(), "{s}")
    }
    for s in ["K", "Ctrl+", "Alt", "Ctrl+J+K", "Ctrl+V"] {
        assert!(parse(s).is_err(), "{s}")
    }
}
