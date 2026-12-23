use gpui::{prelude::*, *};
use koeji_core::{Command, Snapshot, State, ipc};
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::Duration;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Shell::*, WindowsAndMessaging::*},
};

struct Panel {
    state: Option<Snapshot>,
}

fn button(label: &'static str, cmd: Command, accent: bool) -> impl IntoElement {
    div()
        .id(label)
        .rounded_full()
        .px_3()
        .py_1()
        .cursor_pointer()
        .bg(rgb(if accent { 0x95efd1 } else { 0x333741 }))
        .text_color(rgb(if accent { 0x102c23 } else { 0xf1f3fa }))
        .hover(move |s| s.bg(rgb(if accent { 0xbafbe6 } else { 0x454c59 })))
        .child(label)
        .on_click(move |_, _, _| {
            let _ = ipc::send(cmd);
        })
}

impl Panel {
    fn new(pill: bool, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            let mut misses = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(if pill { 75 } else { 500 }))
                    .await;
                let state = ipc::send(Command::Status).ok();
                if state.is_none() {
                    misses += 1;
                    if misses < 3 {
                        continue;
                    }
                } else {
                    misses = 0;
                }
                if pill && state.is_none_or(|s| s.state == State::Idle) {
                    cx.update(|cx| cx.quit());
                    break;
                }
                if this
                    .update(cx, |panel, cx| {
                        if panel.state != state {
                            panel.state = state;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            state: ipc::send(Command::Status).ok(),
        }
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let view = self.state.unwrap_or_default();
        let recording = view.state == State::Recording;
        let status = match self.state {
            None => "Start koeji-daemon to connect",
            Some(s) if s.simulated && recording => "Simulating recording",
            Some(s) if s.simulated && s.state == State::Ready => "Sample ready",
            Some(s) if s.state == State::Ready => "Choose a text field",
            _ => view.state.label(),
        };
        let meter = div()
            .flex()
            .gap_1()
            .items_center()
            .children((0u8..5).map(|i| {
                let power = view.level.saturating_sub(i * 12) as f32;
                div()
                    .w(px(3.))
                    .h(px(4. + power * 0.23))
                    .rounded_full()
                    .bg(rgb(0x95efd1))
            }));
        let row = div()
            .flex()
            .items_center()
            .gap_2()
            .when(recording, |d| d.child(meter))
            .when(!recording, |d| {
                d.child(div().size_2().rounded_full().bg(rgb(if view.state.busy() {
                    0xffb076
                } else {
                    0x95efd1
                })))
            })
            .child(div().flex_1().child(status));
        let base = div()
            .size_full()
            .font_family(if cfg!(windows) {
                "Segoe UI"
            } else {
                "sans-serif"
            })
            .text_size(px(14.))
            .text_color(rgb(0xf6f7fc))
            .bg(rgb(0x191c24));
        base.rounded_full().flex().items_center().px_4().child(
            row.w_full()
                .when(recording, |d| d.child(button("Stop", Command::Stop, true)))
                .when(view.state.recoverable(), |d| {
                    d.child(button("Copy", Command::Copy, true)).child(button(
                        "Retry",
                        Command::Retry,
                        false,
                    ))
                })
                .child(button("×", Command::Cancel, false)),
        )
    }
}
// GPUI normally activates a window on mouse clicks. Only intercept the pill.
#[cfg(windows)]
unsafe extern "system" fn no_focus(
    hwnd: HWND,
    msg: u32,
    wp: usize,
    lp: isize,
    _id: usize,
    _data: usize,
) -> isize {
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as isize;
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

pub fn run(pill: bool) {
    gpui_platform::application().run(move |cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let mut bounds = Bounds::centered(
            None,
            if pill {
                size(px(435.), px(52.))
            } else {
                size(px(834.), px(690.))
            },
            cx,
        );
        let mut options = WindowOptions {
            is_resizable: false,
            ..Default::default()
        };
        if pill {
            bounds.origin.y += bounds.origin.y * 0.65;
            options.kind = WindowKind::PopUp;
            #[cfg(target_os = "linux")]
            if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
                use gpui::layer_shell::*;
                options.kind = WindowKind::LayerShell(LayerShellOptions {
                    namespace: "koeji".into(),
                    layer: Layer::Overlay,
                    anchor: Anchor::BOTTOM,
                    margin: Some((px(0.), px(0.), px(72.), px(0.))),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    ..Default::default()
                });
            }
            options.focus = false;
            options.titlebar = None;
            options.window_background = WindowBackgroundAppearance::Transparent;
        }
        options.window_bounds = Some(WindowBounds::Windowed(bounds));
        if !pill {
            options.is_resizable = true;
            options.window_min_size = Some(size(px(820.), px(520.)));
            cx.open_window(options, |window, cx| {
                window.set_window_title("Koeji");
                cx.new(|cx| crate::dashboard::Dashboard::new(window, cx))
            })
            .detach_and_log_err(cx);
            return;
        }
        cx.open_window(options, move |window, cx| {
            window.set_window_title(if pill { "Koeji pill" } else { "Koeji" });
            #[cfg(windows)]
            if pill
                && let RawWindowHandle::Win32(handle) =
                    HasWindowHandle::window_handle(window).unwrap().as_raw()
            {
                unsafe {
                    let hwnd = handle.hwnd.get() as HWND;
                    let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
                    SetWindowLongW(hwnd, GWL_EXSTYLE, style | WS_EX_NOACTIVATE as i32);
                    assert_ne!(SetWindowSubclass(hwnd, Some(no_focus), 2, 0), 0);
                }
            }
            cx.new(|cx| Panel::new(pill, cx))
        })
        .detach_and_log_err(cx);
    });
}
