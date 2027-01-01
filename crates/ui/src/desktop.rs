use gpui::{prelude::*, *};
use koeji_core::{Command, Snapshot, State, ipc};
#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::Duration;
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Dwm::*,
    System::LibraryLoader::{GetModuleHandleA, GetProcAddress},
    UI::{Shell::*, WindowsAndMessaging::*},
};

use std::time::Instant;

struct Panel {
    view: Snapshot,
    changed: Instant,
    frame: Instant,
    width: f32,
    opacity: f32,
    samples: [f32; 6],
    bars: [f32; 11],
}

fn button(label: &'static str, cmd: Command, accent: bool) -> impl IntoElement {
    let text = matches!(cmd, Command::Retry | Command::Copy);
    div()
        .id(label)
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .h(px(if text { 27. } else { 24. }))
        .min_w(px(if text { 54. } else { 24. }))
        .px(px(if text { 12. } else { 5. }))
        .text_size(px(if text { 12.5 } else { 15. }))
        .cursor_pointer()
        .bg(rgb(if accent { 0xf5f4ef } else { 0x383a39 }))
        .text_color(rgb(if accent { 0x161817 } else { 0xf5f4ef }))
        .hover(move |s| s.bg(rgb(if accent { 0xd6e3da } else { 0x535654 })))
        .child(label)
        .on_click(move |_, _, _| {
            let _ = ipc::send(cmd);
        })
}

// Exponential easing keeps attack and release independent of display refresh rate.
fn follow(value: f32, target: f32, dt: f32, tau: f32) -> f32 {
    target + (value - target) * (-dt / tau).exp()
}

impl Panel {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            let mut misses = 0;
            let mut delay = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let result = cx
                    .background_executor()
                    .spawn(async { ipc::send(Command::Status) })
                    .await;
                let view = match result {
                    Ok(view) => {
                        misses = 0;
                        view
                    }
                    Err(_) if misses < 2 => {
                        misses += 1;
                        delay = 60;
                        continue;
                    }
                    Err(_) => {
                        cx.update(|cx| cx.quit());
                        break;
                    }
                };
                delay = match view.state {
                    State::Recording => 40,
                    State::Opening | State::Transcribing | State::Cleaning => 75,
                    _ => 150,
                };
                if this
                    .update(cx, |panel, cx| {
                        let state_changed = panel.view.state != view.state;
                        let level_changed = panel.view.level != view.level;
                        if state_changed {
                            panel.changed = Instant::now();
                            panel.samples.fill(0.);
                        }
                        panel.view = view;
                        if view.state == State::Idle
                            && panel.changed.elapsed() >= Duration::from_millis(150)
                        {
                            cx.quit();
                        } else if view.state == State::Recording {
                            let sample = (view.level as f32 / 65.).min(1.);
                            let active = sample > 0. || panel.samples.iter().any(|x| *x > 0.);
                            panel.samples.rotate_right(1);
                            panel.samples[0] = sample;
                            if state_changed || level_changed || active {
                                cx.notify();
                            }
                        } else if state_changed {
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
            view: Snapshot {
                state: State::Opening,
                ..Default::default()
            },
            changed: Instant::now(),
            frame: Instant::now(),
            width: 42.,
            opacity: 0.,
            samples: [0.; 6],
            bars: [3.; 11],
        }
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = (now - self.frame).as_secs_f32().min(0.05);
        self.frame = now;
        let t = (now - self.changed).as_secs_f32();
        let state = self.view.state;
        let recording = state == State::Recording;
        let done = matches!(state, State::Copied | State::Sent);
        let idle = state == State::Idle;
        let recover = state.recoverable() && !done;
        let target = match state {
            State::Recording => 122.,
            State::Opening | State::Transcribing | State::Cleaning => 94.,
            State::Idle => 36.,
            State::Copied | State::Sent => 104.,
            State::Empty => 180.,
            _ if recover => 284.,
            _ => 308.,
        };
        self.width = follow(self.width, target, dt, 0.055);
        self.opacity = follow(self.opacity, if idle { 0. } else { 1. }, dt, 0.042);
        if (state.busy() && !recording)
            || (recording
                && (self.samples.iter().any(|x| *x > 0.) || self.bars.iter().any(|h| *h > 3.1)))
            || t < 0.35
        {
            window.request_animation_frame()
        }
        let mut row = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(if recover { 8. } else { 7. }))
            .w(px(self.width))
            .h(px(if recover { 44. } else { 36. }))
            .rounded_full()
            .overflow_hidden()
            .border_1()
            .border_color(rgb(0x393c39))
            .bg(rgb(0x111312))
            .text_color(rgb(0xf7f6f2))
            .text_size(px(13.))
            .opacity(self.opacity)
            .font_family(if cfg!(windows) {
                "Segoe UI"
            } else {
                "sans-serif"
            });
        if state.busy() {
            let mut wave = div().flex().items_center().justify_center().gap(px(2.6));
            for (i, h) in self.bars.iter_mut().enumerate() {
                let distance = i.abs_diff(5);
                let envelope = 1. - distance as f32 * 0.13;
                let level = self.samples[distance];
                let goal = if recording {
                    3. + envelope * 19. * level
                } else {
                    3. + 7. * (t * 5. - i as f32 * 0.36).sin().powi(2)
                };
                *h = follow(*h, goal, dt, if *h < goal { 0.036 } else { 0.105 });
                wave = wave.child(
                    div()
                        .w(px(2.))
                        .h(px(*h))
                        .rounded_full()
                        .bg(rgb(if recording { 0xf7f6f2 } else { 0xb6beb9 })),
                );
            }
            row = row
                .child(button("\u{d7}", Command::Cancel, false))
                .child(wave)
                .when(recording, |d| {
                    d.child(button("\u{2713}", Command::Stop, true))
                });
        } else if done {
            row = row.child(if state == State::Copied {
                "\u{2713}  Copied"
            } else {
                "Paste sent"
            });
        } else if !idle {
            let label = match state {
                State::Ready if self.view.simulated => "Sample ready",
                State::Ready => "Couldn’t paste",
                State::CleanupFailed => "Rewrite failed",
                State::MissingTools => "Paste tools missing",
                _ => state.label(),
            };
            row = row
                .when(recover, |d| d.pl(px(16.)).pr(px(9.)))
                .child(
                    div()
                        .when(recover, |d| d.flex_1())
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(label),
                )
                .when(recover, |d| {
                    d.child(button("Copy", Command::Copy, true)).child(button(
                        "Retry",
                        Command::Retry,
                        false,
                    ))
                })
                .child(button("\u{d7}", Command::Cancel, false));
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(row)
    }
}

#[core::prelude::v1::test]
fn easing_matches_across_refresh_rates() {
    let run = |fps: u32| (0..fps / 10).fold(0., |x, _| follow(x, 1., 1. / fps as f32, 0.055));
    assert!((run(60) - run(120)).abs() < 0.0001);
    assert!((0.8..1.).contains(&run(60)));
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

// Clear GPUI's Windows DWM backdrop/shadow so only the rounded DirectComposition pill is visible.
#[cfg(windows)]
unsafe fn strip_dwm_frame(hwnd: HWND) {
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }
    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        data: *mut std::ffi::c_void,
        size: usize,
    }
    type SetWca = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

    unsafe {
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        SetWindowLongW(hwnd, GWL_STYLE, style | WS_POPUP as i32);
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_NOACTIVATE as i32);

        let user32 = GetModuleHandleA(c"user32.dll".as_ptr().cast());
        if !user32.is_null()
            && let Some(proc) =
                GetProcAddress(user32, c"SetWindowCompositionAttribute".as_ptr().cast())
        {
            let set_wca: SetWca = std::mem::transmute(proc);
            let mut accent = AccentPolicy {
                state: 0,
                flags: 0,
                gradient_color: 0,
                animation_id: 0,
            };
            let mut data = WindowCompositionAttribData {
                attrib: 0x13,
                data: (&raw mut accent).cast(),
                size: std::mem::size_of::<AccentPolicy>(),
            };
            let _ = set_wca(hwnd, &raw mut data);
        }

        let policy = DWMNCRP_DISABLED as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY as u32,
            (&raw const policy).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let corner = DWMWCP_DONOTROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corner).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

pub fn run() {
    gpui_platform::application().run(move |cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let mut bounds = Bounds::centered(None, size(px(320.), px(48.)), cx);
        let mut options = WindowOptions {
            is_resizable: false,
            ..Default::default()
        };
        {
            bounds.origin.y = bounds.origin.y * 2. - px(72.);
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
        cx.open_window(options, move |window, cx| {
            window.set_window_title("Koeji pill");
            #[cfg(windows)]
            if let RawWindowHandle::Win32(handle) =
                HasWindowHandle::window_handle(window).unwrap().as_raw()
            {
                unsafe {
                    let hwnd = handle.hwnd.get() as HWND;
                    strip_dwm_frame(hwnd);
                    assert_ne!(SetWindowSubclass(hwnd, Some(no_focus), 2, 0), 0);
                }
            }
            cx.new(Panel::new)
        })
        .detach_and_log_err(cx);
    });
}
