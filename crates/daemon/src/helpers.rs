//! Check the same external programs the clipboard and input backends launch.
//! Probe PATH each time so installing a missing package takes effect immediately.
pub fn wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
            || std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s.eq_ignore_ascii_case("wayland")))
}
#[cfg(target_os = "linux")]
pub fn session() -> &'static str {
    use std::env;
    if !wayland() {
        return "X11";
    }
    let desktop = env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_lowercase();
    let set = |s: &str| env::var_os(s).is_some_and(|v| !v.is_empty());
    if set("HYPRLAND_INSTANCE_SIGNATURE") {
        "Hyprland"
    } else if set("NIRI_SOCKET") || desktop.contains("niri") {
        "Niri"
    } else if set("SWAYSOCK") || desktop.contains("sway") {
        "Sway"
    } else {
        "Wayland"
    }
}

pub fn requirement_gaps(session: &str, has: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if session == "X11" {
        if !has("xclip") && !has("xsel") {
            missing.push("Install xclip or xsel for clipboard access.")
        }
        if !has("xdotool") {
            missing.push("Install xdotool for window detection and paste.")
        }
    } else {
        if !has("wl-copy") || !has("wl-paste") {
            missing.push("Install wl-clipboard for wl-copy and wl-paste.")
        }
        if session == "Hyprland" {
            if !has("hyprctl") {
                missing.push("Install Hyprland’s hyprctl for window detection and paste.")
            }
        } else if !has("wtype") && !has("dotool") && !has("ydotool") {
            missing.push("Install wtype, dotool, or ydotool with ydotoold for paste shortcuts.")
        }
    }
    missing
}
#[cfg(target_os = "linux")]
pub fn installed(program: &str) -> bool {
    use std::{env, ffi::CString, os::unix::ffi::OsStrExt};
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|dir| {
        let path = dir.join(program);
        path.is_file()
            && CString::new(path.as_os_str().as_bytes())
                .is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::X_OK) == 0 })
    })
}

#[test]
fn clipboard_and_input_alternatives_are_session_specific() {
    let mut tools = vec!["wl-copy", "hyprctl"];
    assert_eq!(
        requirement_gaps("Hyprland", |s| tools.contains(&s)).len(),
        1
    );
    tools.push("wl-paste");
    assert!(requirement_gaps("Hyprland", |s| tools.contains(&s)).is_empty());
    assert_eq!(requirement_gaps("Niri", |s| tools.contains(&s)).len(), 1);
    tools.push("wtype");
    assert!(requirement_gaps("Niri", |s| tools.contains(&s)).is_empty());
    assert_eq!(requirement_gaps("X11", |s| tools.contains(&s)).len(), 2);
    assert!(requirement_gaps("X11", |s| matches!(s, "xsel" | "xdotool")).is_empty());
}
