use serde_json::{Value, json};

#[tauri::command]
pub async fn diagnostics() -> Value {
    #[cfg(target_os = "linux")]
    {
        use koeji_daemon::helpers::{installed, requirement_gaps, session};
        let name = session();
        let mut gaps = requirement_gaps(name, installed);
        if name == "Wayland"
            && std::env::var("XDG_CURRENT_DESKTOP")
                .is_ok_and(|v| v.to_lowercase().contains("hyprland"))
        {
            gaps.push("Launch Koeji in a Hyprland session with HYPRLAND_INSTANCE_SIGNATURE set.")
        }
        if !std::env::var_os("XDG_RUNTIME_DIR")
            .is_some_and(|v| std::path::Path::new(&v).is_absolute())
        {
            gaps.push("Launch Koeji inside a graphical login with XDG_RUNTIME_DIR set.")
        }
        json!({"session":name,"missing":gaps})
    }
    #[cfg(not(target_os = "linux"))]
    json!({"session":null,"missing":[]})
}

// Only fixed documentation URLs are permitted. No shell or compositor changes.
#[tauri::command]
pub fn open_guide(guide: String) -> Result<(), String> {
    let url = match guide.as_str() {
        "Hyprland" | "Hyprland Lua" => "https://wiki.hypr.land/configuring/core/binds/",
        "Hyprland legacy" => "https://wiki.hypr.land/0.51.0/configuring/binds/",
        "Niri" => "https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html",
        "Sway" => "https://man.archlinux.org/man/sway.5.en",
        "Wayland" => "https://github.com/Pranab-kr/koeji/blob/main/docs/LINUX.md",
        _ => return Err("Unknown shortcut guide".into()),
    };
    let mut cmd = std::process::Command::new("xdg-open");
    for name in koeji_daemon::provider::SERVICES {
        cmd.env_remove(format!("{}_API_KEY", name.to_uppercase()));
    }
    let mut child = cmd.arg(url).spawn().map_err(|_| format!("Open {url}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
