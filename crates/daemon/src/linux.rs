//! Compositor and X11 helpers are executed directly. Transcript bytes only travel on stdin.
use std::{
    fs,
    io::{Read, Write},
    os::unix::{fs::MetadataExt, io::AsRawFd, process::CommandExt},
    process::{Command, Output, Stdio},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU8, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const TOOL_TIMEOUT: Duration = Duration::from_secs(2);
const CLIPBOARD_SETTLE_MS: u64 = 30;
const RESTORE_DELAY_MS: u64 = 600;
const MODIFIER_WAIT_MS: u64 = 350;
const MAX_CLIPBOARD_BYTES: usize = 32 * 1024 * 1024;

const HYPR_SYNTAX_UNKNOWN: u8 = 0;
const HYPR_SYNTAX_LUA: u8 = 1;
const HYPR_SYNTAX_LEGACY: u8 = 2;

static PASTE_LOCK: Mutex<()> = Mutex::new(());
static PASTE_GENERATION: AtomicU64 = AtomicU64::new(1);
static PENDING_RESTORE: Mutex<Option<PendingRestore>> = Mutex::new(None);
static HYPR_DISPATCH_SYNTAX: AtomicU8 = AtomicU8::new(HYPR_SYNTAX_UNKNOWN);
static YDOTOOL_SYNTAX: OnceLock<YdotoolSyntax> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Desktop {
    Hyprland,
    Wayland,
    X11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    desktop: Desktop,
    window: u64,
    pub(crate) terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipboardContent {
    data: Vec<u8>,
    mime: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ClipboardSnapshot {
    Empty,
    Saved(ClipboardContent),
    Failed,
}

struct PendingRestore {
    generation: u64,
    pasted: Vec<u8>,
    original: ClipboardSnapshot,
}

fn env_non_empty(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty())
}

fn desktop() -> Desktop {
    let wayland = env_non_empty("WAYLAND_DISPLAY")
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"));
    if wayland {
        if env_non_empty("HYPRLAND_INSTANCE_SIGNATURE") {
            Desktop::Hyprland
        } else {
            Desktop::Wayland
        }
    } else {
        Desktop::X11
    }
}

fn helper(tool: &str) -> Command {
    let mut cmd = Command::new(tool);
    for name in crate::provider::SERVICES {
        cmd.env_remove(format!("{}_API_KEY", name.to_uppercase()));
    }
    cmd
}

fn kill_group(pid: u32) {
    if let Ok(pgid) = i32::try_from(pid) {
        unsafe {
            libc::killpg(pgid, libc::SIGKILL);
        }
    }
}

// Run a helper in its own process group with a hard deadline so a frozen
// clipboard owner or forked child (such as wl-paste's cat) can never stall
// the daemon or leak open pipes.
fn run_bounded_output(mut cmd: Command, timeout: Duration) -> Option<Output> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = cmd.spawn().ok()?;
    let pid = child.id();
    let mut stdout_pipe = child.stdout.take()?;
    let mut stderr_pipe = child.stderr.take()?;
    let out_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf);
        buf
    });
    let err_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    kill_group(pid);
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = out_handle.join();
                    let _ = err_handle.join();
                    return None;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => {
                kill_group(pid);
                let _ = child.wait();
                let _ = out_handle.join();
                let _ = err_handle.join();
                return None;
            }
        }
    };
    Some(Output {
        status,
        stdout: out_handle.join().unwrap_or_default(),
        stderr: err_handle.join().unwrap_or_default(),
    })
}

// Pipe bytes to a helper whose stdout/stderr are null so daemonizing clipboard
// helpers (wl-copy, xclip) can fork and let the parent exit immediately.
fn run_bounded_stdin(mut cmd: Command, input: &[u8], timeout: Duration) -> bool {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(input).is_err()
    {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    }
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return false,
        }
    }
}

fn output(tool: &str, args: &[&str]) -> Option<String> {
    let mut cmd = helper(tool);
    cmd.args(args);
    let out = run_bounded_output(cmd, TOOL_TIMEOUT)?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

const TERMINAL_CLASSES: &[&str] = &[
    "alacritty",
    "kitty",
    "com.mitchellh.ghostty",
    "ghostty",
    "foot",
    "footclient",
    "org.codeberg.dnkl.foot",
    "wezterm",
    "org.wezfurlong.wezterm",
    "konsole",
    "org.kde.konsole",
    "yakuake",
    "org.kde.yakuake",
    "gnome-terminal-server",
    "gnome-terminal",
    "org.gnome.terminal",
    "org.gnome.console",
    "kgx",
    "org.gnome.ptyxis",
    "ptyxis",
    "com.raggesilver.blackbox",
    "blackbox",
    "xterm",
    "uxterm",
    "urxvt",
    "rxvt",
    "st",
    "st-256color",
    "tilix",
    "com.gexperts.tilix",
    "terminator",
    "xfce4-terminal",
    "qterminal",
    "lxterminal",
    "sakura",
    "terminology",
    "rio",
    "contour",
    "dev.warp.warp",
    "warp",
    "tabby",
    "guake",
    "tilda",
    "cool-retro-term",
    "zutty",
];

const TERMINAL_CLASS_PREFIXES: &[&str] = &["org.omarchy.", "tui."];

fn is_terminal_class(class: &str) -> bool {
    let class = class.trim().to_ascii_lowercase();
    if class.is_empty() {
        return false;
    }
    TERMINAL_CLASSES.contains(&class.as_str())
        || TERMINAL_CLASS_PREFIXES.iter().any(|p| class.starts_with(p))
        || class.ends_with("-terminal")
        || class.ends_with(".terminal")
}

fn wm_class_is_terminal(raw: &str) -> bool {
    // xprop outputs: WM_CLASS(STRING) = "konsole", "konsole"
    let value = raw.split_once('=').map_or(raw, |(_, rhs)| rhs);
    value
        .split(',')
        .map(|part| part.trim().trim_matches('"').trim_matches('\''))
        .any(is_terminal_class)
}

fn hypr_has_terminal_tag(info: &serde_json::Value) -> bool {
    info["tags"].as_array().is_some_and(|tags| {
        tags.iter().any(|tag| {
            tag.as_str()
                .is_some_and(|s| s.trim_end_matches('*').eq_ignore_ascii_case("terminal"))
        })
    })
}

fn hypr_target(json: &str) -> Option<Target> {
    let info: serde_json::Value = serde_json::from_str(json).ok()?;
    let window =
        u64::from_str_radix(info["address"].as_str()?.trim_start_matches("0x"), 16).ok()?;
    if window == 0 {
        return None;
    }
    let class = info["class"].as_str().unwrap_or("");
    let initial = info["initialClass"].as_str().unwrap_or("");
    let terminal =
        hypr_has_terminal_tag(&info) || is_terminal_class(class) || is_terminal_class(initial);
    Some(Target {
        desktop: Desktop::Hyprland,
        window,
        terminal,
    })
}

pub fn target() -> Option<Target> {
    match desktop() {
        Desktop::Hyprland => hypr_target(&output("hyprctl", &["-j", "activewindow"])?),
        Desktop::Wayland => Some(Target {
            desktop: Desktop::Wayland,
            window: 1,
            terminal: false,
        }),
        Desktop::X11 => {
            let id = output("xdotool", &["getactivewindow"])?;
            let id_trimmed = id.trim();
            let window = id_trimmed.parse().ok()?;
            if window == 0 {
                return None;
            }
            let terminal = output("xprop", &["-id", id_trimmed, "WM_CLASS"])
                .map(|raw| wm_class_is_terminal(&raw))
                .or_else(|| {
                    output("xdotool", &["getwindowclassname", id_trimmed])
                        .map(|cls| is_terminal_class(&cls))
                })
                .unwrap_or(false);
            Some(Target {
                desktop: Desktop::X11,
                window,
                terminal,
            })
        }
    }
}

pub fn same_target(a: Option<Target>, b: Option<Target>) -> bool {
    a.is_some() && a == b
}

const PREFERRED_TEXT_MIMES: &[&str] = &[
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];

fn preferred_wayland_mime(types: &str) -> Option<String> {
    let offered: Vec<&str> = types
        .lines()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();
    PREFERRED_TEXT_MIMES
        .iter()
        .find_map(|want| {
            offered
                .iter()
                .find(|t| t.eq_ignore_ascii_case(want))
                .map(|t| (*t).to_string())
        })
        .or_else(|| {
            offered
                .iter()
                .find(|t| t.to_ascii_lowercase().starts_with("text/plain"))
                .map(|t| (*t).to_string())
        })
        .or_else(|| offered.first().map(|t| (*t).to_string()))
}

fn preferred_x11_target(targets: &str) -> Option<String> {
    let offered: Vec<&str> = targets
        .lines()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();
    const X11_TEXT: &[&str] = &[
        "UTF8_STRING",
        "text/plain;charset=utf-8",
        "text/plain",
        "STRING",
        "TEXT",
    ];
    X11_TEXT
        .iter()
        .find_map(|want| {
            offered
                .iter()
                .find(|t| t.eq_ignore_ascii_case(want))
                .map(|t| (*t).to_string())
        })
        .or_else(|| {
            offered
                .iter()
                .find(|t| {
                    !matches!(
                        **t,
                        "TARGETS"
                            | "TIMESTAMP"
                            | "MULTIPLE"
                            | "SAVE_TARGETS"
                            | "ATOM_PAIR"
                            | "DELETE"
                    )
                })
                .map(|t| (*t).to_string())
        })
}

fn wl_paste_says_empty(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("nothing is copied") || lower.contains("no selection")
}

fn xclip_says_empty(stderr: &str) -> bool {
    let lower = stderr.to_ascii_lowercase();
    lower.contains("not available") || lower.contains("cannot convert")
}

fn read_wayland_mime(mime: &str) -> Result<Option<Vec<u8>>, ()> {
    let mut cmd = helper("wl-paste");
    cmd.args(["--no-newline", "--type", mime]);
    let Some(out) = run_bounded_output(cmd, TOOL_TIMEOUT) else {
        return Err(());
    };
    if out.status.success() {
        Ok((!out.stdout.is_empty()).then_some(out.stdout))
    } else if wl_paste_says_empty(&String::from_utf8_lossy(&out.stderr)) {
        Ok(None)
    } else {
        Err(())
    }
}

fn read_x11_target(target: &str) -> Result<Option<Vec<u8>>, ()> {
    let mut cmd = helper("xclip");
    cmd.args(["-selection", "clipboard", "-out", "-target", target]);
    if let Some(out) = run_bounded_output(cmd, TOOL_TIMEOUT) {
        if out.status.success() {
            return Ok((!out.stdout.is_empty()).then_some(out.stdout));
        }
        if xclip_says_empty(&String::from_utf8_lossy(&out.stderr)) {
            return Ok(None);
        }
        return Err(());
    }
    let mut xsel = helper("xsel");
    xsel.args(["--clipboard", "--output"]);
    let Some(out) = run_bounded_output(xsel, TOOL_TIMEOUT) else {
        return Err(());
    };
    if out.status.success() {
        Ok((!out.stdout.is_empty()).then_some(out.stdout))
    } else {
        Err(())
    }
}

fn snapshot_clipboard(d: Desktop) -> ClipboardSnapshot {
    match d {
        Desktop::Hyprland | Desktop::Wayland => {
            let mut cmd = helper("wl-paste");
            cmd.arg("--list-types");
            let Some(out) = run_bounded_output(cmd, TOOL_TIMEOUT) else {
                return ClipboardSnapshot::Failed;
            };
            if !out.status.success() {
                return if wl_paste_says_empty(&String::from_utf8_lossy(&out.stderr)) {
                    ClipboardSnapshot::Empty
                } else {
                    ClipboardSnapshot::Failed
                };
            }
            let Some(mime) = preferred_wayland_mime(&String::from_utf8_lossy(&out.stdout)) else {
                return ClipboardSnapshot::Empty;
            };
            match read_wayland_mime(&mime) {
                Ok(Some(data)) if data.len() <= MAX_CLIPBOARD_BYTES => {
                    ClipboardSnapshot::Saved(ClipboardContent { data, mime })
                }
                Ok(Some(_)) => ClipboardSnapshot::Failed,
                Ok(None) => ClipboardSnapshot::Empty,
                Err(()) => ClipboardSnapshot::Failed,
            }
        }
        Desktop::X11 => {
            let mut cmd = helper("xclip");
            cmd.args(["-selection", "clipboard", "-out", "-target", "TARGETS"]);
            if let Some(out) = run_bounded_output(cmd, TOOL_TIMEOUT) {
                if !out.status.success() {
                    return if xclip_says_empty(&String::from_utf8_lossy(&out.stderr)) {
                        ClipboardSnapshot::Empty
                    } else {
                        ClipboardSnapshot::Failed
                    };
                }
                let Some(target) = preferred_x11_target(&String::from_utf8_lossy(&out.stdout))
                else {
                    return ClipboardSnapshot::Empty;
                };
                return match read_x11_target(&target) {
                    Ok(Some(data)) if data.len() <= MAX_CLIPBOARD_BYTES => {
                        ClipboardSnapshot::Saved(ClipboardContent { data, mime: target })
                    }
                    Ok(Some(_)) => ClipboardSnapshot::Failed,
                    Ok(None) => ClipboardSnapshot::Empty,
                    Err(()) => ClipboardSnapshot::Failed,
                };
            }
            match read_x11_target("UTF8_STRING") {
                Ok(Some(data)) if data.len() <= MAX_CLIPBOARD_BYTES => {
                    ClipboardSnapshot::Saved(ClipboardContent {
                        data,
                        mime: "UTF8_STRING".into(),
                    })
                }
                Ok(Some(_)) => ClipboardSnapshot::Failed,
                Ok(None) => ClipboardSnapshot::Empty,
                Err(()) => ClipboardSnapshot::Failed,
            }
        }
    }
}

fn write_clipboard_bytes(d: Desktop, data: &[u8], mime: &str) -> bool {
    match d {
        Desktop::Hyprland | Desktop::Wayland => {
            let mut cmd = helper("wl-copy");
            cmd.args(["--type", mime]);
            run_bounded_stdin(cmd, data, TOOL_TIMEOUT)
        }
        Desktop::X11 => {
            let mut cmd = helper("xclip");
            cmd.args(["-selection", "clipboard", "-in"]);
            if !matches!(
                mime,
                "UTF8_STRING" | "text/plain;charset=utf-8" | "text/plain" | "STRING" | "TEXT"
            ) {
                cmd.args(["-target", mime]);
            }
            if run_bounded_stdin(cmd, data, TOOL_TIMEOUT) {
                return true;
            }
            let mut xsel = helper("xsel");
            xsel.args(["--clipboard", "--input"]);
            run_bounded_stdin(xsel, data, TOOL_TIMEOUT)
        }
    }
}

fn clear_clipboard(d: Desktop) {
    match d {
        Desktop::Hyprland | Desktop::Wayland => {
            let mut cmd = helper("wl-copy");
            cmd.arg("--clear");
            let _ = run_bounded_output(cmd, TOOL_TIMEOUT);
        }
        Desktop::X11 => {
            let mut xsel = helper("xsel");
            xsel.args(["--clipboard", "--clear"]);
            if run_bounded_output(xsel, TOOL_TIMEOUT).is_none_or(|o| !o.status.success()) {
                let _ = write_clipboard_bytes(d, b"", "UTF8_STRING");
            }
        }
    }
}

fn still_holds(d: Desktop, pasted: &[u8]) -> Option<bool> {
    let current = match d {
        Desktop::Hyprland | Desktop::Wayland => read_wayland_mime("text/plain;charset=utf-8"),
        Desktop::X11 => read_x11_target("UTF8_STRING"),
    };
    match current {
        Ok(Some(bytes)) => Some(bytes == pasted),
        Ok(None) => Some(false),
        Err(()) => None,
    }
}

fn merge_pending(
    fresh: ClipboardSnapshot,
    pending: Option<(ClipboardSnapshot, Vec<u8>)>,
) -> ClipboardSnapshot {
    match (fresh, pending) {
        (ClipboardSnapshot::Saved(current), Some((original, previous_paste)))
            if current.data == previous_paste =>
        {
            original
        }
        (fresh, _) => fresh,
    }
}

pub fn copy(text: &str) -> bool {
    let _guard = PASTE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _ = PENDING_RESTORE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    write_clipboard_bytes(desktop(), text.as_bytes(), "text/plain;charset=utf-8")
}

// --- Modifier release guard via /dev/input EVIOCGKEY (best-effort) ---
// Degrades silently when the user is not in the `input` group.
const EVIOCGBIT_EV_KEY_96: libc::Ioctl =
    ((2u32 << 30) | (96u32 << 16) | ((b'E' as u32) << 8) | 0x21) as libc::Ioctl;
const EVIOCGKEY_96: libc::Ioctl =
    ((2u32 << 30) | (96u32 << 16) | ((b'E' as u32) << 8) | 0x18) as libc::Ioctl;

fn bit_set(bits: &[u8; 96], code: usize) -> bool {
    (bits[code / 8] & (1 << (code % 8))) != 0
}

fn wait_for_modifier_release() {
    let Ok(entries) = fs::read_dir("/dev/input") else {
        return;
    };
    let mut keyboards = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("event") {
            continue;
        }
        let Ok(file) = fs::File::open(entry.path()) else {
            continue;
        };
        let mut supported = [0u8; 96];
        let rc = unsafe {
            libc::ioctl(
                file.as_raw_fd(),
                EVIOCGBIT_EV_KEY_96,
                supported.as_mut_ptr(),
            )
        };
        // KEY_ENTER=28, KEY_A=30, KEY_Z=44
        if rc >= 0 && bit_set(&supported, 28) && bit_set(&supported, 30) && bit_set(&supported, 44)
        {
            keyboards.push(file);
        }
    }
    if keyboards.is_empty() {
        return;
    }
    // LEFTCTRL, LEFTSHIFT, RIGHTSHIFT, LEFTALT, RIGHTCTRL, RIGHTALT, LEFTMETA, RIGHTMETA
    const MODIFIERS: &[usize] = &[29, 42, 54, 56, 97, 100, 125, 126];
    let deadline = Instant::now() + Duration::from_millis(MODIFIER_WAIT_MS);
    while Instant::now() < deadline {
        let held = keyboards.iter().any(|file| {
            let mut state = [0u8; 96];
            let rc = unsafe { libc::ioctl(file.as_raw_fd(), EVIOCGKEY_96, state.as_mut_ptr()) };
            rc >= 0 && MODIFIERS.iter().any(|&code| bit_set(&state, code))
        });
        if !held {
            break;
        }
        thread::sleep(Duration::from_millis(15));
    }
}

// --- Hyprland native sendshortcut dispatcher (Wayland + XWayland safe) ---
fn hypr_lua_dispatch(terminal: bool) -> &'static str {
    if terminal {
        r#"hl.dsp.send_shortcut({ mods = "CTRL SHIFT", key = "v" })"#
    } else {
        r#"hl.dsp.send_shortcut({ mods = "CTRL", key = "v" })"#
    }
}

fn hypr_legacy_args(terminal: bool) -> [&'static str; 4] {
    if terminal {
        ["dispatch", "sendshortcut", "CTRL SHIFT,", "v"]
    } else {
        ["dispatch", "sendshortcut", "CTRL,", "v"]
    }
}

fn run_hypr_dispatch(args: &[&str]) -> bool {
    let mut cmd = helper("hyprctl");
    cmd.args(args);
    let Some(out) = run_bounded_output(cmd, TOOL_TIMEOUT) else {
        return false;
    };
    // hyprctl can exit 0 even on dispatcher errors; literal "ok" marks success.
    out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "ok"
}

fn send_via_hyprctl(terminal: bool) -> bool {
    let lua = ["dispatch", hypr_lua_dispatch(terminal)];
    let legacy = hypr_legacy_args(terminal);
    match HYPR_DISPATCH_SYNTAX.load(Ordering::Relaxed) {
        HYPR_SYNTAX_LUA => return run_hypr_dispatch(&lua),
        HYPR_SYNTAX_LEGACY => return run_hypr_dispatch(&legacy),
        _ => {}
    }
    if run_hypr_dispatch(&lua) {
        HYPR_DISPATCH_SYNTAX.store(HYPR_SYNTAX_LUA, Ordering::Relaxed);
        return true;
    }
    if run_hypr_dispatch(&legacy) {
        HYPR_DISPATCH_SYNTAX.store(HYPR_SYNTAX_LEGACY, Ordering::Relaxed);
        return true;
    }
    false
}

fn send_via_wtype(terminal: bool) -> bool {
    let mut cmd = helper("wtype");
    cmd.args(["-M", "ctrl"]);
    if terminal {
        cmd.args(["-M", "shift"]);
    }
    cmd.args(["-k", "v"]);
    if terminal {
        cmd.args(["-m", "shift"]);
    }
    cmd.args(["-m", "ctrl"]);
    run_bounded_output(cmd, TOOL_TIMEOUT).is_some_and(|o| o.status.success())
}

fn dotool_paste_script(terminal: bool) -> &'static str {
    if terminal {
        "key ctrl+shift+v\n"
    } else {
        "key ctrl+v\n"
    }
}

fn send_via_dotool(terminal: bool) -> bool {
    let cmd = helper("dotool");
    run_bounded_stdin(cmd, dotool_paste_script(terminal).as_bytes(), TOOL_TIMEOUT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum YdotoolSyntax {
    Symbolic,
    RawKeycodes,
}

fn classify_ydotool_syntax(help: &str) -> Option<YdotoolSyntax> {
    let lower = help.to_ascii_lowercase();
    if lower.contains("syntax: <keycode>:<pressed>")
        || lower.contains("[keycodes]")
        || lower.contains("using raw keycodes")
    {
        Some(YdotoolSyntax::RawKeycodes)
    } else if lower.contains("separated by plus (+)")
        || (lower.contains("<key sequence>") && lower.contains("alt+r"))
    {
        Some(YdotoolSyntax::Symbolic)
    } else {
        None
    }
}

fn ydotool_key_args(terminal: bool, syntax: YdotoolSyntax) -> &'static [&'static str] {
    match (terminal, syntax) {
        (false, YdotoolSyntax::Symbolic) => &["key", "ctrl+v"],
        (true, YdotoolSyntax::Symbolic) => &["key", "ctrl+shift+v"],
        (false, YdotoolSyntax::RawKeycodes) => &["key", "29:1", "47:1", "47:0", "29:0"],
        (true, YdotoolSyntax::RawKeycodes) => {
            &["key", "29:1", "42:1", "47:1", "47:0", "42:0", "29:0"]
        }
    }
}

fn ydotool_command() -> Command {
    let mut cmd = helper("ydotool");
    if !env_non_empty("YDOTOOL_SOCKET") {
        let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        let candidates = [
            format!("{runtime}/.ydotool_socket"),
            "/tmp/.ydotool_socket".to_string(),
            "/run/ydotoold/socket".to_string(),
        ];
        let uid = unsafe { libc::getuid() };
        if let Some(socket) = candidates
            .iter()
            .find(|p| fs::metadata(p).is_ok_and(|m| m.uid() == 0 || m.uid() == uid))
        {
            cmd.env("YDOTOOL_SOCKET", socket);
        }
    }
    cmd
}

fn detect_ydotool_syntax() -> YdotoolSyntax {
    if let Some(syntax) = YDOTOOL_SYNTAX.get() {
        return *syntax;
    }
    let mut cmd = ydotool_command();
    cmd.args(["key", "--help"]);
    if let Some(out) = run_bounded_output(cmd, TOOL_TIMEOUT) {
        let mut help = String::from_utf8_lossy(&out.stdout).into_owned();
        help.push('\n');
        help.push_str(&String::from_utf8_lossy(&out.stderr));
        if let Some(syntax) = classify_ydotool_syntax(&help) {
            return *YDOTOOL_SYNTAX.get_or_init(|| syntax);
        }
    }
    YdotoolSyntax::RawKeycodes
}

fn send_via_ydotool(terminal: bool) -> bool {
    let syntax = detect_ydotool_syntax();
    let mut cmd = ydotool_command();
    cmd.args(ydotool_key_args(terminal, syntax));
    run_bounded_output(cmd, TOOL_TIMEOUT).is_some_and(|o| o.status.success())
}

fn send_via_xdotool(terminal: bool) -> bool {
    let mut cmd = helper("xdotool");
    cmd.args([
        "key",
        "--clearmodifiers",
        if terminal { "ctrl+shift+v" } else { "ctrl+v" },
    ]);
    let ok = run_bounded_output(cmd, TOOL_TIMEOUT).is_some_and(|o| o.status.success());
    // xdotool --clearmodifiers synthetically re-presses modifiers that were held
    // at start; if the user released them mid-call they stay latched on XTEST.
    // Release push modifiers unconditionally to avoid stuck Ctrl/Alt/Super.
    let mut cleanup = helper("xdotool");
    cleanup.args([
        "keyup",
        "Control_L",
        "Control_R",
        "Shift_L",
        "Shift_R",
        "Alt_L",
        "Alt_R",
        "Super_L",
        "Super_R",
    ]);
    let _ = run_bounded_output(cleanup, TOOL_TIMEOUT);
    ok
}

fn shortcut(dest: Target) -> bool {
    match dest.desktop {
        Desktop::Hyprland => {
            send_via_hyprctl(dest.terminal)
                || send_via_wtype(dest.terminal)
                || send_via_dotool(dest.terminal)
                || send_via_ydotool(dest.terminal)
        }
        Desktop::Wayland => {
            send_via_wtype(dest.terminal)
                || send_via_dotool(dest.terminal)
                || send_via_ydotool(dest.terminal)
        }
        Desktop::X11 => {
            send_via_xdotool(dest.terminal)
                || send_via_dotool(dest.terminal)
                || send_via_ydotool(dest.terminal)
        }
    }
}

pub fn paste(text: &str, expected: Option<Target>, _explicit: bool) -> bool {
    let Some(dest) = expected else {
        eprintln!("Paste skipped: no original target");
        return false;
    };
    if target() != Some(dest) {
        eprintln!("Paste skipped: active window changed");
        return false;
    }

    if dest.desktop != Desktop::X11 && !crate::helpers::installed("wl-paste") {
        return false;
    }
    let _paste_guard = PASTE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let pending = PENDING_RESTORE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .map(|p| (p.original, p.pasted));

    let fresh = snapshot_clipboard(dest.desktop);
    let prior = merge_pending(fresh, pending);

    if !write_clipboard_bytes(dest.desktop, text.as_bytes(), "text/plain;charset=utf-8") {
        eprintln!("Paste failed: could not write to clipboard");
        return false;
    }

    thread::sleep(Duration::from_millis(CLIPBOARD_SETTLE_MS));
    wait_for_modifier_release();

    let sent = target() == Some(dest) && shortcut(dest);
    let generation = PASTE_GENERATION.fetch_add(1, Ordering::Relaxed);
    let pasted_bytes = text.as_bytes().to_vec();
    *PENDING_RESTORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(PendingRestore {
        generation,
        pasted: pasted_bytes,
        original: prior,
    });

    let desktop_kind = dest.desktop;
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(RESTORE_DELAY_MS));
        let _paste_guard = PASTE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pending = {
            let mut slot = PENDING_RESTORE.lock().unwrap_or_else(|e| e.into_inner());
            if slot.as_ref().is_some_and(|p| p.generation == generation) {
                slot.take()
            } else {
                None
            }
        };
        let Some(pending) = pending else {
            return;
        };
        if still_holds(desktop_kind, &pending.pasted) == Some(true) {
            match pending.original {
                ClipboardSnapshot::Saved(content) => {
                    let _ = write_clipboard_bytes(desktop_kind, &content.data, &content.mime);
                }
                ClipboardSnapshot::Empty => clear_clipboard(desktop_kind),
                ClipboardSnapshot::Failed => {}
            }
        }
    });
    sent
}

#[test]
fn hyprland_handles_no_window_focus_change_tags_and_terminals() {
    assert!(hypr_target("{}").is_none());
    let a = hypr_target(r#"{"address":"0xa","class":"org.kde.konsole"}"#).unwrap();
    let b = hypr_target(r#"{"address":"0xb","class":"editor"}"#).unwrap();
    let c = hypr_target(r#"{"address":"0xc","class":"","initialClass":"kitty"}"#).unwrap();
    let d = hypr_target(r#"{"address":"0xd","class":"custom","tags":["terminal*"]}"#).unwrap();
    let e = hypr_target(r#"{"address":"0xe","class":"steam","tags":["not-terminal"]}"#).unwrap();
    assert_ne!(a, b);
    assert!(a.terminal && !b.terminal && c.terminal && d.terminal && !e.terminal);
    assert!(wm_class_is_terminal(
        r#"WM_CLASS(STRING) = "kitty", "kitty""#
    ));
    assert!(wm_class_is_terminal(
        r#"WM_CLASS(STRING) = "konsole", "konsole""#
    ));
    assert!(!wm_class_is_terminal(
        r#"WM_CLASS(STRING) = "stalonetray", "stalonetray""#
    ));
    assert!(!wm_class_is_terminal(
        r#"WM_CLASS(STRING) = "firefox", "Navigator""#
    ));
}

#[test]
fn clipboard_mime_selection_and_pending_merge() {
    assert_eq!(
        preferred_wayland_mime("text/html\ntext/plain;charset=utf-8\nUTF8_STRING").as_deref(),
        Some("text/plain;charset=utf-8")
    );
    assert_eq!(
        preferred_wayland_mime("image/png\nimage/jpeg").as_deref(),
        Some("image/png")
    );
    assert_eq!(
        preferred_x11_target("TARGETS\nTIMESTAMP\nUTF8_STRING\ntext/html").as_deref(),
        Some("UTF8_STRING")
    );
    assert_eq!(
        preferred_x11_target("TARGETS\nimage/png").as_deref(),
        Some("image/png")
    );
    assert!(wl_paste_says_empty("Nothing is copied\n"));
    assert!(wl_paste_says_empty("No selection"));
    assert!(!wl_paste_says_empty("Broken pipe"));

    let orig = ClipboardSnapshot::Saved(ClipboardContent {
        data: b"original".to_vec(),
        mime: "text/plain;charset=utf-8".into(),
    });
    let first = ClipboardSnapshot::Saved(ClipboardContent {
        data: b"first transcript".to_vec(),
        mime: "text/plain;charset=utf-8".into(),
    });
    assert_eq!(
        merge_pending(first, Some((orig.clone(), b"first transcript".to_vec()))),
        orig
    );
    let newer = ClipboardSnapshot::Saved(ClipboardContent {
        data: b"user copy".to_vec(),
        mime: "text/plain;charset=utf-8".into(),
    });
    assert_eq!(
        merge_pending(newer.clone(), Some((orig, b"first transcript".to_vec()))),
        newer
    );
}

#[test]
fn hyprland_and_ydotool_dispatch_formatting() {
    assert_eq!(
        hypr_lua_dispatch(false),
        r#"hl.dsp.send_shortcut({ mods = "CTRL", key = "v" })"#
    );
    assert_eq!(
        hypr_lua_dispatch(true),
        r#"hl.dsp.send_shortcut({ mods = "CTRL SHIFT", key = "v" })"#
    );
    assert_eq!(
        hypr_legacy_args(false),
        ["dispatch", "sendshortcut", "CTRL,", "v"]
    );
    assert_eq!(
        hypr_legacy_args(true),
        ["dispatch", "sendshortcut", "CTRL SHIFT,", "v"]
    );
    assert_eq!(
        classify_ydotool_syntax("Syntax: <keycode>:<pressed>"),
        Some(YdotoolSyntax::RawKeycodes)
    );
    assert_eq!(
        classify_ydotool_syntax("separated by plus (+)\nFor example: alt+r"),
        Some(YdotoolSyntax::Symbolic)
    );
    assert_eq!(
        ydotool_key_args(false, YdotoolSyntax::RawKeycodes),
        ["key", "29:1", "47:1", "47:0", "29:0"]
    );
    assert_eq!(
        ydotool_key_args(true, YdotoolSyntax::RawKeycodes),
        ["key", "29:1", "42:1", "47:1", "47:0", "42:0", "29:0"]
    );
    assert_eq!(dotool_paste_script(false), "key ctrl+v\n");
    assert_eq!(dotool_paste_script(true), "key ctrl+shift+v\n");
}
