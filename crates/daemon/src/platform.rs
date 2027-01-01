use crate::desktop::Event;
use clipboard_win::{Clipboard, raw};
use koeji_core::Command;
use std::{
    io,
    ptr::null_mut,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::mpsc::UnboundedSender;
use windows_sys::{
    Win32::{
        Foundation::*,
        Security::*,
        System::{DataExchange::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

const MAX_SNAPSHOT_BYTES: usize = 32 * 1024 * 1024;
const CLIPBOARD_SETTLE_MS: u64 = 30;
const RESTORE_DELAY_MS: u64 = 550;
const MODIFIER_WAIT_MS: u64 = 350;

static PASTE_LOCK: Mutex<()> = Mutex::new(());
static PASTE_TOKEN: AtomicU64 = AtomicU64::new(1);
static PENDING_RESTORE: Mutex<Option<PendingRestore>> = Mutex::new(None);

struct PendingRestore {
    generation: u64,
    token: [u8; 8],
    records: Vec<(u32, Vec<u8>)>,
}

pub struct Hotkey(u32, Option<std::thread::JoinHandle<()>>);
impl Drop for Hotkey {
    fn drop(&mut self) {
        if unsafe { PostThreadMessageW(self.0, WM_QUIT, 0, 0) } != 0
            && let Some(thread) = self.1.take()
        {
            let _ = thread.join();
        }
    }
}
pub fn start(shortcut: &str, tx: UnboundedSender<Event>) -> Result<Hotkey, String> {
    let (flags, key) = hotkey(shortcut)?;
    let (ready, rx) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || unsafe {
        let hwnd = CreateWindowExW(
            0,
            w!("Static"),
            w!("Koeji"),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if hwnd.is_null() || RegisterHotKey(hwnd, 1, flags, key) == 0 {
            let _ = ready.send(Err(format!(
                "Cannot register shortcut. Choose another --hotkey. {}",
                io::Error::last_os_error()
            )));
            return;
        }
        let _ = ready.send(Ok(GetCurrentThreadId()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let action = match msg.message {
                WM_HOTKEY => Some(Event::Request(Command::Toggle, None)),
                _ => {
                    DispatchMessageW(&msg);
                    None
                }
            };
            if let Some(event) = action {
                let _ = tx.send(event);
            }
        }
    });
    Ok(Hotkey(rx.recv().map_err(|e| e.to_string())??, Some(thread)))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target {
    window: usize,
    focus: usize,
    caret: usize,
}

fn window_class(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut class = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&class[..n as usize])
}

fn window_title(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut title = [0u16; 128];
    let n = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&title[..n as usize])
}

pub fn target() -> Option<Target> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || window_title(hwnd) == "Koeji pill" {
            return None;
        }
        let mut pid = 0u32;
        let tid = GetWindowThreadProcessId(hwnd, &mut pid);
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let has_gui = (tid != 0 && GetGUIThreadInfo(tid, &mut info) != 0)
            || GetGUIThreadInfo(0, &mut info) != 0;
        let (focus, caret) = if has_gui {
            (info.hwndFocus as usize, info.hwndCaret as usize)
        } else {
            (0, 0)
        };
        Some(Target {
            window: hwnd as usize,
            focus,
            caret,
        })
    }
}

pub fn capture_target() -> Option<Target> {
    resolve_editor(target()?, target, editable_target)
}

fn resolve_editor(
    initial: Target,
    mut refresh: impl FnMut() -> Option<Target>,
    editable: impl Fn(Target) -> Option<bool>,
) -> Option<Target> {
    // UI Automation can initially expose only the host pane of a cold editor.
    // Retry discovery only, never a paste that may already have been delivered.
    let mut current = initial;
    for delay in [25, 50, 75] {
        if let Some(accepted) = editable(current) {
            return accepted.then_some(current);
        }
        std::thread::sleep(Duration::from_millis(delay));
        let next = refresh()?;
        if next.window != current.window || (current.focus != 0 && next.focus != current.focus) {
            return None;
        }
        current = next;
    }
    editable(current)?.then_some(current)
}

pub fn same_target(a: Option<Target>, b: Option<Target>) -> bool {
    matches!(
        (a, b),
        (Some(x), Some(y)) if x.window == y.window && (x.focus == y.focus || x.focus == 0 || y.focus == 0)
    )
}

fn current_focus(dest: Target) -> Option<Target> {
    target().filter(|t| t.window == dest.window && t.focus == dest.focus)
}

pub fn copy(text: &str) -> bool {
    let _guard = PASTE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _ = PENDING_RESTORE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    clipboard_win::set_clipboard_string(text).is_ok()
}

fn is_shell_surface(class: &str) -> bool {
    matches!(
        class,
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TaskListThumbnailWnd"
    )
}

// A successful SendInput call says nothing about whether the control accepts text.
// Prefer the focused accessibility element over a possibly stale window caret.
// None means the editor could not yet be identified. Explicit denials are final.
fn editable_target(dest: Target) -> Option<bool> {
    use windows::Win32::{System::Com::*, UI::Accessibility::*};
    if is_shell_surface(&window_class(dest.window as HWND)) {
        return Some(false);
    }
    if dest.focus == 0 {
        return None;
    }
    let terminal = paste_shortcut(dest) != PasteShortcut::CtrlV
        || window_class(dest.window as HWND) == "ConsoleWindowClass";
    let native_caret = dest.caret != 0 && dest.caret == dest.focus;
    thread_local! {
        static AUTOMATION: Option<IUIAutomation> = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
    }
    let check = |automation: &IUIAutomation| -> windows::core::Result<Option<bool>> {
        unsafe {
            let focused = automation.GetFocusedElement()?;
            if focused.CurrentIsPassword()?.as_bool() || !focused.CurrentIsEnabled()?.as_bool() {
                return Ok(Some(false));
            }
            let kind = focused.CurrentControlType()?;
            if let Ok(value) =
                focused.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            {
                if value.CurrentIsReadOnly()?.as_bool() {
                    return Ok(Some(false));
                }
                return Ok([
                    UIA_EditControlTypeId,
                    UIA_DocumentControlTypeId,
                    UIA_ComboBoxControlTypeId,
                    UIA_CustomControlTypeId,
                ]
                .contains(&kind)
                .then_some(true));
            }
            if terminal || kind == UIA_EditControlTypeId {
                return Ok(Some(true));
            }
            Ok((native_caret
                && [
                    UIA_CustomControlTypeId,
                    UIA_PaneControlTypeId,
                    UIA_DocumentControlTypeId,
                    UIA_WindowControlTypeId,
                ]
                .contains(&kind))
            .then_some(true))
        }
    };
    AUTOMATION.with(|client| {
        client
            .as_ref()
            .and_then(|c| check(c).ok())
            .unwrap_or((native_caret || terminal).then_some(true))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntegrityCheck {
    Level(u32),
    Denied,
    Unknown,
}

fn integrity_blocks_input(foreground: IntegrityCheck, ours: Option<u32>) -> bool {
    match foreground {
        IntegrityCheck::Denied => true,
        IntegrityCheck::Level(fg) => ours.is_some_and(|me| fg > me),
        IntegrityCheck::Unknown => false,
    }
}

unsafe fn process_integrity_level(process: HANDLE) -> Option<u32> {
    let mut token: HANDLE = null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut needed = 0u32;
    let _ = unsafe { GetTokenInformation(token, TokenIntegrityLevel, null_mut(), 0, &mut needed) };
    if needed == 0 {
        unsafe { CloseHandle(token) };
        return None;
    }
    let mut buf = vec![0u8; needed as usize];
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    unsafe { CloseHandle(token) };
    if ok == 0 {
        return None;
    }
    let label = unsafe { &*(buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()) };
    let sid = label.Label.Sid;
    if sid.is_null() {
        return None;
    }
    let count = unsafe { *GetSidSubAuthorityCount(sid) };
    if count == 0 {
        return None;
    }
    Some(unsafe { *GetSidSubAuthority(sid, (count - 1) as u32) })
}

// Windows UIPI silently drops SendInput targeting a higher-integrity (Admin)
// window. Detect it up front so Koeji reports failure instead of false success.
fn window_is_elevated(hwnd: HWND) -> bool {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return false;
        }
        let ours = process_integrity_level(GetCurrentProcess());
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let foreground = if handle.is_null() {
            if GetLastError() == ERROR_ACCESS_DENIED {
                IntegrityCheck::Denied
            } else {
                IntegrityCheck::Unknown
            }
        } else {
            let level = process_integrity_level(handle);
            CloseHandle(handle);
            level.map_or(IntegrityCheck::Unknown, IntegrityCheck::Level)
        };
        integrity_blocks_input(foreground, ours)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PasteShortcut {
    CtrlV,
    CtrlShiftV,
    ShiftInsert,
}

fn shortcut_for_class(class: &str) -> PasteShortcut {
    let lower = class.to_ascii_lowercase();
    match lower.as_str() {
        "cascadia_hosting_window_class"
        | "org.wezfurlong.wezterm"
        | "alacritty"
        | "ghostty"
        | "rio"
        | "kitty" => PasteShortcut::CtrlShiftV,
        "mintty" => PasteShortcut::ShiftInsert,
        _ => PasteShortcut::CtrlV,
    }
}

fn paste_shortcut(dest: Target) -> PasteShortcut {
    let main_class = window_class(dest.window as HWND);
    let primary = shortcut_for_class(&main_class);
    if primary != PasteShortcut::CtrlV || dest.focus == 0 || dest.focus == dest.window {
        return primary;
    }
    shortcut_for_class(&window_class(dest.focus as HWND))
}

fn transient_marker_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Koeji.TransientPaste")) }
}

fn is_transient_or_history_format(fmt: u32) -> bool {
    if fmt == 0 {
        return true;
    }
    let marker = transient_marker_format();
    if marker != 0 && fmt == marker {
        return true;
    }
    let mut name = [0u16; 128];
    let n = unsafe { GetClipboardFormatNameW(fmt, name.as_mut_ptr(), name.len() as i32) };
    if n <= 0 {
        return false;
    }
    matches!(
        String::from_utf16_lossy(&name[..n as usize]).as_str(),
        "ExcludeClipboardContentFromMonitorProcessing"
            | "CanIncludeInClipboardHistory"
            | "CanUploadToCloudClipboard"
            | "Koeji.TransientPaste"
    )
}

// Snapshot readable memory-backed clipboard formats (text, images, files, rich
// formats). Skip synthesized or empty/unreadable metadata formats instead of
// aborting dictation.
fn snapshot() -> Vec<(u32, Vec<u8>)> {
    let mut records = Vec::new();
    let mut total = 0usize;
    let has_dib =
        unsafe { IsClipboardFormatAvailable(8) != 0 || IsClipboardFormatAvailable(17) != 0 };
    let mut fmt = 0;
    loop {
        fmt = unsafe { EnumClipboardFormats(fmt) };
        if fmt == 0 {
            break;
        }
        if fmt == 2 && has_dib {
            continue;
        }
        if !matches!(fmt, 1 | 7 | 8 | 13 | 15 | 16 | 17 | 0xc000..=0xffff) {
            continue;
        }
        if fmt >= 0xc000 && is_transient_or_history_format(fmt) {
            continue;
        }
        let mut bytes = Vec::new();
        if raw::get_vec(fmt, &mut bytes).is_err() || bytes.is_empty() {
            continue;
        }
        if total.saturating_add(bytes.len()) > MAX_SNAPSHOT_BYTES {
            continue;
        }
        total += bytes.len();
        records.push((fmt, bytes));
    }
    records
}

fn restore(records: &[(u32, Vec<u8>)]) {
    if raw::empty().is_ok() {
        for (format, data) in records {
            if raw::set_without_clear(*format, data).is_err() {
                eprintln!("Clipboard format {format} could not be restored")
            }
        }
    }
}

fn set_history_suppression() {
    unsafe {
        let exclude = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if exclude != 0 {
            let _ = raw::set_without_clear(exclude, &1u32.to_le_bytes());
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if history != 0 {
            let _ = raw::set_without_clear(history, &0u32.to_le_bytes());
        }
        let cloud = RegisterClipboardFormatW(w!("CanUploadToCloudClipboard"));
        if cloud != 0 {
            let _ = raw::set_without_clear(cloud, &0u32.to_le_bytes());
        }
    }
}

fn clipboard_has_token(marker: u32, token: &[u8; 8]) -> bool {
    if marker == 0 {
        return false;
    }
    let mut data = Vec::new();
    raw::get_vec(marker, &mut data).is_ok() && data.as_slice() == token
}

pub fn paste(text: &str, expected: Option<Target>, _explicit: bool) -> bool {
    let Some(dest) = expected else {
        eprintln!("Paste skipped: no original target");
        return false;
    };
    let Some(current) = current_focus(dest) else {
        eprintln!("Paste skipped: foreground window changed");
        return false;
    };
    if window_is_elevated(dest.window as HWND) {
        eprintln!("Paste skipped: target window is elevated (Administrator)");
        return false;
    }
    let Some(dest) = resolve_editor(current, target, editable_target) else {
        eprintln!("Paste skipped: focused control is not editable");
        return false;
    };
    let shortcut = paste_shortcut(dest);
    clipboard_paste(
        text,
        || current_focus(dest).is_some(),
        || {
            wait_and_clear_modifiers(shortcut);
            current_focus(dest).and_then(editable_target) == Some(true)
                && current_focus(dest).is_some()
                && send_paste(shortcut)
        },
    )
}

fn clipboard_paste(text: &str, focused: impl Fn() -> bool, send: impl FnOnce() -> bool) -> bool {
    let _paste_guard = PASTE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let superseded = PENDING_RESTORE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();

    let Ok(guard) = Clipboard::new_attempts(30) else {
        return false;
    };
    let marker = transient_marker_format();
    let previous = match superseded {
        Some(prev) if clipboard_has_token(marker, &prev.token) => prev.records,
        _ => snapshot(),
    };
    if !focused() {
        return false;
    }
    if raw::set_string(text).is_err() {
        restore(&previous);
        return false;
    }
    let generation = PASTE_TOKEN.fetch_add(1, Ordering::Relaxed);
    let token = generation.to_le_bytes();
    if marker != 0 {
        let _ = raw::set_without_clear(marker, &token);
    }
    set_history_suppression();
    drop(guard);

    std::thread::sleep(Duration::from_millis(CLIPBOARD_SETTLE_MS));
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let sent = focused() && send();

    *PENDING_RESTORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(PendingRestore {
        generation,
        token,
        records: previous,
    });
    let expected_text = text.to_owned();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(RESTORE_DELAY_MS));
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
        if let Ok(_lock) = Clipboard::new_attempts(15) {
            let mut current = Vec::new();
            let text_matches =
                raw::get_string(&mut current).is_ok() && current == expected_text.as_bytes();
            let still_ours = unsafe { GetClipboardSequenceNumber() } == sequence
                || (clipboard_has_token(marker, &pending.token) && text_matches);
            if still_ours {
                restore(&pending.records);
            }
        }
    });
    sent
}

fn is_key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn make_key_input(vk: u16, key_up: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u16;
    let mut flags = if key_up { KEYEVENTF_KEYUP } else { 0 };
    if matches!(vk, VK_INSERT | VK_RCONTROL | VK_RMENU | VK_LWIN | VK_RWIN) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn send_inputs(inputs: &[INPUT]) -> bool {
    if inputs.is_empty() {
        return true;
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        ) == inputs.len() as u32
    }
}

// Wait briefly for the user to release global hotkey modifiers (e.g. Ctrl+Alt+K)
// before injecting Ctrl+V, then release any conflicting modifier that remains
// logically pressed.
fn wait_and_clear_modifiers(shortcut: PasteShortcut) {
    let watched = [
        VK_LCONTROL,
        VK_RCONTROL,
        VK_LMENU,
        VK_RMENU,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_LWIN,
        VK_RWIN,
    ];
    let deadline = Instant::now() + Duration::from_millis(MODIFIER_WAIT_MS);
    while Instant::now() < deadline && watched.iter().any(|&vk| is_key_down(vk)) {
        std::thread::sleep(Duration::from_millis(15));
    }
    let interfering: &[u16] = match shortcut {
        PasteShortcut::CtrlV => &[VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN, VK_LSHIFT, VK_RSHIFT],
        PasteShortcut::CtrlShiftV => &[VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN],
        PasteShortcut::ShiftInsert => &[
            VK_LMENU,
            VK_RMENU,
            VK_LWIN,
            VK_RWIN,
            VK_LCONTROL,
            VK_RCONTROL,
        ],
    };
    let releases: Vec<INPUT> = interfering
        .iter()
        .copied()
        .filter(|&vk| is_key_down(vk))
        .map(|vk| make_key_input(vk, true))
        .collect();
    if !releases.is_empty() {
        let _ = send_inputs(&releases);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn paste_chord(shortcut: PasteShortcut) -> (&'static [u16], u16) {
    match shortcut {
        PasteShortcut::CtrlV => (&[VK_CONTROL], VK_V),
        PasteShortcut::CtrlShiftV => (&[VK_CONTROL, VK_SHIFT], VK_V),
        PasteShortcut::ShiftInsert => (&[VK_SHIFT], VK_INSERT),
    }
}

// Hold modifiers around the main keystroke so apps that read GetKeyState
// asynchronously (Chromium, Electron, WinUI, terminals) reliably see the chord.
fn send_paste(shortcut: PasteShortcut) -> bool {
    let (mods, key) = paste_chord(shortcut);
    let mut pressed = Vec::with_capacity(mods.len());
    for &m in mods {
        if !send_inputs(&[make_key_input(m, false)]) {
            for &held in pressed.iter().rev() {
                let _ = send_inputs(&[make_key_input(held, true)]);
            }
            return false;
        }
        pressed.push(m);
    }
    std::thread::sleep(Duration::from_millis(15));
    let down_ok = send_inputs(&[make_key_input(key, false)]);
    std::thread::sleep(Duration::from_millis(15));
    let up_ok = send_inputs(&[make_key_input(key, true)]);
    std::thread::sleep(Duration::from_millis(35));
    let mut mod_up_ok = true;
    for &m in pressed.iter().rev() {
        mod_up_ok &= send_inputs(&[make_key_input(m, true)]);
    }
    down_ok && up_ok && mod_up_ok
}

fn hotkey(value: &str) -> Result<(u32, u32), String> {
    let invalid = || {
        format!(
            "Invalid shortcut {value}. Use a modifier and a letter, digit, arrow, function key, Enter or Space."
        )
    };
    let upper = value.to_ascii_uppercase();
    let mut parts = upper.split('+');
    let key = parts.next_back().ok_or_else(invalid)?;
    let code = match key {
        "SPACE" => VK_SPACE,
        "ENTER" => VK_RETURN,
        "ARROWLEFT" => VK_LEFT,
        "ARROWRIGHT" => VK_RIGHT,
        "ARROWUP" => VK_UP,
        "ARROWDOWN" => VK_DOWN,
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => u16::from(s.as_bytes()[0]),
        s if s.starts_with('F') => {
            VK_F1
                + s[1..]
                    .parse::<u16>()
                    .ok()
                    .filter(|v| (1..=24).contains(v))
                    .ok_or_else(invalid)?
                - 1
        }
        _ => return Err(invalid()),
    };
    let mut flags = 0;
    for part in parts {
        let flag = match part {
            "CTRL" => MOD_CONTROL,
            "ALT" => MOD_ALT,
            "SHIFT" => MOD_SHIFT,
            "SUPER" => MOD_WIN,
            _ => return Err(invalid()),
        };
        if flags & flag != 0 {
            return Err(invalid());
        }
        flags |= flag;
    }
    if flags == 0 {
        return Err(invalid());
    }
    Ok((flags | MOD_NOREPEAT, u32::from(code)))
}

#[test]
fn sends_one_paste_chord_instead_of_typing() {
    assert_eq!(paste_chord(PasteShortcut::CtrlV), (&[VK_CONTROL][..], VK_V));
    assert_eq!(
        paste_chord(PasteShortcut::CtrlShiftV),
        (&[VK_CONTROL, VK_SHIFT][..], VK_V)
    );
    assert_eq!(
        paste_chord(PasteShortcut::ShiftInsert),
        (&[VK_SHIFT][..], VK_INSERT)
    );
    assert_eq!(
        shortcut_for_class("CASCADIA_HOSTING_WINDOW_CLASS"),
        PasteShortcut::CtrlShiftV
    );
    assert_eq!(shortcut_for_class("mintty"), PasteShortcut::ShiftInsert);
    assert_eq!(shortcut_for_class("Notepad"), PasteShortcut::CtrlV);
    assert_eq!(
        shortcut_for_class("Chrome_WidgetWin_1"),
        PasteShortcut::CtrlV
    );
    assert!(is_shell_surface("Progman"));
    assert!(is_shell_surface("Shell_TrayWnd"));
    assert!(!is_shell_surface("Chrome_WidgetWin_1"));
}

#[test]
fn editor_can_become_ready_after_the_first_focus_query() {
    let initial = Target {
        window: 1,
        focus: 2,
        caret: 0,
    };
    let ready = Target {
        caret: 2,
        ..initial
    };
    assert_eq!(
        resolve_editor(initial, || Some(ready), |t| (t.caret == 2).then_some(true)),
        Some(ready)
    );
    let other = Target {
        focus: 3,
        caret: 3,
        ..initial
    };
    assert_eq!(
        resolve_editor(initial, || Some(other), |t| (t.caret != 0).then_some(true)),
        None
    );
    assert_eq!(resolve_editor(initial, || None, |_| None), None);
    assert_eq!(
        resolve_editor(initial, || panic!("denied"), |_| Some(false)),
        None
    );
}

#[test]
fn target_comparison_ignores_blinking_caret_and_integrity_blocks_elevated() {
    let a = Target {
        window: 100,
        focus: 200,
        caret: 0,
    };
    let b = Target {
        window: 100,
        focus: 200,
        caret: 300,
    };
    let c = Target {
        window: 100,
        focus: 0,
        caret: 0,
    };
    let d = Target {
        window: 101,
        focus: 200,
        caret: 0,
    };
    assert!(same_target(Some(a), Some(b)));
    assert!(same_target(Some(a), Some(c)));
    assert!(!same_target(Some(a), Some(d)));
    assert!(!same_target(None, Some(a)));
    assert!(integrity_blocks_input(IntegrityCheck::Denied, Some(0x2000)));
    assert!(integrity_blocks_input(
        IntegrityCheck::Level(0x3000),
        Some(0x2000)
    ));
    assert!(!integrity_blocks_input(
        IntegrityCheck::Level(0x2000),
        Some(0x2000)
    ));
    assert!(!integrity_blocks_input(
        IntegrityCheck::Unknown,
        Some(0x2000)
    ));
}

#[test]
fn shortcut_validation() {
    assert_eq!(
        hotkey("ctrl+Alt+k").unwrap(),
        (MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 75)
    );
    assert_eq!(hotkey("Ctrl+Space").unwrap().1, u32::from(VK_SPACE));
    assert_eq!(hotkey("Super+F7").unwrap().1, u32::from(VK_F7));
    for bad in ["K", "Ctrl+", "Alt+ab", "Ctrl+Ctrl+A", "Oops+F"] {
        assert!(hotkey(bad).is_err())
    }
}

#[test]
#[ignore = "Temporarily uses the Windows clipboard with an invisible editor"]
fn temporary_editor_delivery() {
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            w!("Edit"),
            w!(""),
            ES_MULTILINE as u32,
            0,
            0,
            500,
            200,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        assert!(!hwnd.is_null());
        let previous = clipboard_win::get_clipboard_string().ok();
        let samples = [
            "Hello, currently testing the application. ",
            "All good! \u{58f0} \u{1f399}",
        ];
        // Back-to-back pastes within the restore window must still restore the
        // original user clipboard rather than the first transcript.
        for text in samples {
            assert!(clipboard_paste(
                text,
                || true,
                || {
                    SendMessageW(hwnd, WM_PASTE, 0, 0);
                    true
                }
            ));
        }
        std::thread::sleep(Duration::from_millis(RESTORE_DELAY_MS + 250));
        assert!(
            clipboard_win::get_clipboard_string().ok() == previous,
            "clipboard not restored after back-to-back pastes"
        );
        let mut buffer = [0u16; 256];
        let count = GetWindowTextW(hwnd, buffer.as_mut_ptr(), 256);
        DestroyWindow(hwnd);
        assert!(
            String::from_utf16_lossy(&buffer[..count as usize]) == samples.concat(),
            "pasted text differs"
        );
    }
}
