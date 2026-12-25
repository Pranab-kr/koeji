use crate::settings;
use global_hotkey::{GlobalHotKeyManager, hotkey::HotKey as Shortcut};

pub struct Binding {
    manager: Option<GlobalHotKeyManager>,
    active: Option<Shortcut>,
    pub label: String,
}
impl Binding {
    pub fn new(args: &[String]) -> Self {
        let mut this = Self {
            manager: None,
            active: None,
            label: String::new(),
        };
        if settings::wayland() {
            this.label = "Set your shortcut in Settings → Recording".into();
            return this;
        }
        this.manager = GlobalHotKeyManager::new().ok();
        let key = args
            .windows(2)
            .rfind(|a| a[0] == "--hotkey")
            .map(|a| a[1].clone())
            .or_else(|| {
                koeji_core::history::History::open(args.iter().any(|s| s == "--simulate"))
                    .ok()
                    .map(|db| settings::shortcut(&db))
            })
            .unwrap_or_else(|| "Ctrl+Alt+K".into());
        if let Err(e) = this.apply(&key) {
            this.label = e;
        }
        this
    }
    pub fn save(&mut self, sim: bool, value: &str) -> Result<(), String> {
        let db = koeji_core::history::History::open(sim).map_err(|e| e.to_string())?;
        let old = self.label.clone();
        self.apply(value)?;
        if let Err(e) = db.set("shortcut", value) {
            let _ = self.apply(&old);
            return Err(e.to_string());
        }
        Ok(())
    }
    fn apply(&mut self, value: &str) -> Result<(), String> {
        let key = parse(value)?;
        let manager = self
            .manager
            .as_ref()
            .ok_or("Shortcut service unavailable")?;
        if self.active == Some(key) {
            return Ok(());
        }
        manager
            .register(key)
            .map_err(|_| format!("{value} is unavailable. Choose another shortcut in Settings."))?;
        if let Some(old) = self.active
            && manager.unregister(old).is_err()
        {
            let _ = manager.unregister(key);
            return Err("Could not release previous shortcut".into());
        }
        self.active = Some(key);
        self.label = value.into();
        Ok(())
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

#[test]
fn custom_bindings() {
    for s in ["Ctrl+Alt+K", "Shift+F8", "Ctrl+Space", "Super+Alt+9"] {
        assert!(parse(s).is_ok(), "{s}")
    }
    for s in ["K", "Ctrl+", "Alt", "Ctrl+J+K", "Ctrl+V"] {
        assert!(parse(s).is_err(), "{s}")
    }
}
