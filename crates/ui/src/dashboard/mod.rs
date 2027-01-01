mod controls;
mod dialogs;
mod pages;
mod preferences;
mod setup;

use super::{Event, Session, block_on, settings, shortcuts, system, updates};
use controls::*;
use gpui::{prelude::*, *};
use gpui_component::{
    Theme, ThemeMode,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
};
use koeji_core::{
    Command, Snapshot, State,
    history::History,
    ipc,
    profile::{self, Mode, Provider, Stage},
    rules::{Kind, Rule, Rules},
};
use koeji_daemon::provider;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

const PAGES: [(&str, &str); 5] = [
    ("Overview", "house"),
    ("History", "history"),
    ("Vocabulary", "book-open"),
    ("Insights", "chart-no-axes-column"),
    ("Settings", "settings-2"),
];
const TABS: [&str; 5] = ["Recording", "Transcription", "Rewrite", "History", "Models"];
const CONTENT_WIDTH: f32 = 990.;
type Cx<'a> = Context<'a, Dashboard>;

#[derive(Clone)]
enum Modal {
    Shortcut(String),
    Rule(Kind, Option<usize>),
    DeleteRule(usize),
    DeleteHistory(i64),
    RemoveKey(String),
    DeleteModel(crate::installer::ModelFiles),
    Retention,
}

pub struct Dashboard {
    session: Session,
    page: usize,
    tab: usize,
    palette: Palette,
    status: Option<Snapshot>,
    offline: String,
    sim: bool,
    config: settings::Config,
    draft: settings::Draft,
    loaded: bool,
    config_error: String,
    diagnostics: Value,
    activity: settings::Activity,
    expanded: HashSet<i64>,
    query: String,
    history_id: u64,
    preview: String,
    toast: String,
    modal: Option<Modal>,
    modal_error: String,
    held: String,
    focus: FocusHandle,
    fields: HashMap<&'static str, Entity<InputState>>,
    areas: HashMap<&'static str, Entity<TextareaState>>,
    pickers: HashMap<&'static str, Picker>,
    keys: [String; 2],
    manual: [bool; 2],
    catalog: Vec<String>,
    lookup_id: u64,
    lookup_note: String,
    guide: usize,
    progress: String,
    error: String,
    saving_rule: bool,
    waveform: Entity<pages::Waveform>,
    history_list: ListState,
    insights_cache: pages::InsightsCache,
    compiled_rules: Result<Rules, String>,
    scroll: ScrollHandle,
}

impl Dashboard {
    pub fn new(session: Session, w: &mut Window, cx: &mut Cx) -> Self {
        let dark = matches!(
            w.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let focus = cx.focus_handle();
        w.focus(&focus, cx);
        let waveform = cx.new(|_| pages::Waveform::new());
        let mut this = Self {
            sim: session.simulated,
            session,
            page: 0,
            tab: 0,
            palette: Palette::new(dark),
            status: None,
            offline: String::new(),
            config: Default::default(),
            draft: Default::default(),
            loaded: false,
            config_error: String::new(),
            diagnostics: Value::Null,
            activity: Default::default(),
            expanded: HashSet::new(),
            query: String::new(),
            history_id: 0,
            preview: String::new(),
            toast: String::new(),
            modal: None,
            modal_error: String::new(),
            held: String::new(),
            focus,
            fields: HashMap::new(),
            areas: HashMap::new(),
            pickers: HashMap::new(),
            keys: Default::default(),
            manual: [false; 2],
            catalog: vec![],
            lookup_id: 0,
            lookup_note: String::new(),
            guide: 4,
            progress: String::new(),
            error: String::new(),
            saving_rule: false,
            waveform,
            history_list: ListState::new(0, ListAlignment::Top, px(300.)),
            insights_cache: Default::default(),
            compiled_rules: Ok(Rules::default()),
            scroll: ScrollHandle::new(),
        };
        let dashboard = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            let saving = dashboard
                .read_with(cx, |s, _| !s.progress.is_empty())
                .unwrap_or(false);
            if saving {
                w.minimize_window();
            }
            !saving
        });
        this.theme(dark, w, cx);
        this.check_tools(w, cx);
        cx.on_release(|this, _| this.session.capturing.store(false, Ordering::Release))
            .detach();
        cx.observe_window_activation(w, |this, w, cx| {
            if !w.is_window_active() && matches!(this.modal, Some(Modal::Shortcut(_))) {
                this.dismiss(w, cx);
            }
            if w.is_window_active() && this.loaded {
                this.refresh(None, w, cx);
                this.check_tools(w, cx);
            }
        })
        .detach();
        let updates = this.session.updates.clone();
        cx.spawn_in(w, async move |view, cx| {
            let mut first = true;
            let mut requested = false;
            loop {
                let visible = cx.update(|w, _| w.is_visible()).unwrap_or(false);
                let mut delay = 850;
                if visible || first {
                    let result = cx
                        .background_executor()
                        .spawn(async { ipc::send(Command::Status) })
                        .await;
                    if view
                        .update_in(cx, |this, w, cx| {
                            let old = this.status;
                            match result {
                                Ok(status) => {
                                    this.offline.clear();
                                    if status.state == State::Recording {
                                        delay = if this.page == 0 { 50 } else { 180 };
                                    }
                                    let changed = this.sim != status.simulated;
                                    this.status = Some(status);
                                    this.sim = status.simulated;
                                    this.waveform.update(cx, |wave, cx| {
                                        wave.sync(
                                            status.state == State::Recording,
                                            status.state.busy(),
                                            status.level,
                                            cx,
                                        );
                                    });
                                    if first || changed {
                                        this.load(w, cx);
                                    } else if old.map(|s| s.state) != Some(status.state) {
                                        this.refresh(None, w, cx);
                                        if !status.state.busy() {
                                            this.check_tools(w, cx);
                                        }
                                    }
                                }
                                Err(e) => {
                                    this.status = None;
                                    this.offline = e.to_string();
                                    this.waveform.update(cx, |wave, cx| {
                                        wave.sync(false, false, 0, cx);
                                    });
                                    if first {
                                        this.load(w, cx);
                                    }
                                }
                            }
                            let ui_changed = match (old, this.status) {
                                (Some(a), Some(b)) => {
                                    a.state != b.state
                                        || a.simulated != b.simulated
                                        || a.clean != b.clean
                                }
                                (None, None) => false,
                                _ => true,
                            };
                            if first || requested || ui_changed {
                                cx.notify();
                            }
                            first = false;
                        })
                        .is_err()
                    {
                        break;
                    }
                } else if view.upgrade().is_none() {
                    break;
                }
                // Refresh immediately after a command, even for tray and hotkey actions.
                let timer = cx.background_executor().timer(Duration::from_millis(delay));
                requested = futures_lite::future::or(
                    async {
                        timer.await;
                        false
                    },
                    async { updates.recv().await.is_ok() },
                )
                .await;
            }
        })
        .detach();
        this
    }

    fn work<T: Send + 'static>(
        w: &Window,
        cx: &mut Cx,
        job: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Cx) + 'static,
    ) {
        cx.spawn_in(w, async move |view, cx| {
            let result = cx.background_executor().spawn(async move { job() }).await;
            let _ = view.update_in(cx, |this, w, cx| {
                done(this, result, w, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn load(&mut self, w: &mut Window, cx: &mut Cx) {
        let sim = self.sim;
        self.loaded = false;
        Self::work(
            w,
            cx,
            move || settings::load(sim),
            move |this, result, w, cx| {
                if sim != this.sim {
                    return;
                }
                match result {
                    Err(e) => this.config_error = e,
                    Ok(config) => {
                        this.loaded = true;
                        this.config_error.clear();
                        if !config.needs_setup {
                            this.session.setup_pending.set(false);
                        }
                        if let Some(theme) = &config.theme {
                            this.theme(theme == "dark", w, cx);
                        }
                        this.config = config;
                        this.sync_rules();
                        this.reset(w, cx);
                        this.refresh(None, w, cx);
                    }
                }
            },
        );
    }

    fn check_tools(&mut self, w: &mut Window, cx: &mut Cx) {
        #[cfg(not(target_os = "linux"))]
        let _ = (w, cx);
        #[cfg(target_os = "linux")]
        Self::work(w, cx, system::diagnostics, |this, data, _, _| {
            if this.diagnostics.is_null() {
                this.guide = match data["session"].as_str() {
                    Some("Hyprland") => 0,
                    Some("Niri") => 2,
                    Some("Sway") => 3,
                    _ => 4,
                };
            }
            this.diagnostics = data;
        });
    }

    fn refresh(&mut self, remove: Option<i64>, w: &mut Window, cx: &mut Cx) {
        if !self.loaded || (remove.is_none() && !matches!(self.page, 0 | 1 | 3)) {
            return;
        }
        self.history_id += 1;
        let id = self.history_id;
        let sim = self.sim;
        let scope = match self.page {
            1 => settings::ActivityScope::Search(self.query.clone()),
            3 => settings::ActivityScope::Insights,
            _ => settings::ActivityScope::Recent,
        };
        let debounce = remove.is_none()
            && matches!(&scope, settings::ActivityScope::Search(q) if !q.is_empty());
        cx.spawn_in(w, async move |view, cx| {
            if debounce {
                cx.background_executor()
                    .timer(Duration::from_millis(180))
                    .await;
                if view
                    .read_with(cx, |t, _| t.history_id != id)
                    .unwrap_or(true)
                {
                    return;
                }
            }
            let result = cx
                .background_executor()
                .spawn(async move { settings::activity(sim, scope, remove) })
                .await;
            let _ = view.update_in(cx, |this, w, cx| {
                if sim != this.sim {
                    return;
                }
                match result {
                    Ok(update) if id == this.history_id => {
                        if let Some(rows) = update.rows {
                            let count = rows.len();
                            this.activity.rows = rows;
                            this.history_list.reset_with_uniform_height(count, px(96.));
                        }
                        if let Some(grid) = update.grid {
                            this.insights_cache = pages::InsightsCache::from_grid(&grid);
                            this.activity.grid = grid;
                        }
                    }
                    Ok(_) if remove.is_some() => this.refresh(None, w, cx),
                    Ok(_) => (),
                    Err(e) => this.message(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn message(&mut self, text: impl Into<String>, cx: &mut Cx) {
        self.toast = text.into();
        let message = self.toast.clone();
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
            let _ = view.update(cx, |this, cx| {
                if this.toast == message {
                    this.toast.clear();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn navigate(&mut self, page: usize, tab: usize, w: &mut Window, cx: &mut Cx) {
        if (self.page, self.tab) == (page, tab) {
            return;
        }
        self.page = page;
        self.tab = tab;
        self.scroll.set_offset(point(px(0.), px(0.)));
        w.focus(&self.focus, cx);
        self.refresh(None, w, cx);
        self.lookup(false, w, cx);
        cx.notify();
    }

    fn theme(&mut self, dark: bool, w: &mut Window, cx: &mut Cx) {
        self.palette = Palette::new(dark);
        Theme::change(
            if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            Some(w),
            cx,
        );
        Theme::update(cx, |t| {
            t.background = rgb(self.palette.card).into();
            t.foreground = rgb(self.palette.text).into();
            t.border = rgb(self.palette.line).into();
            t.radius = px(9.);
        });
    }

    fn command(&self, cmd: Command) {
        let _ = self.session.tx.try_send(Event::Control(cmd));
    }
    fn copy(&mut self, text: String, cx: &mut Cx) {
        self.copy_with(text, "Copied", cx);
    }
    fn copy_with(&mut self, text: String, label: &'static str, cx: &mut Cx) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.message(label, cx);
    }

    fn pages(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let width = f32::from(w.viewport_size().width);
        let compact = width <= 910.;
        let pad = if compact {
            22.
        } else {
            (width * 0.04).clamp(24., 56.)
        };
        let mut content = column()
            .w_full()
            .max_w(px(CONTENT_WIDTH))
            .px(px(pad))
            .pt(px(31.))
            .pb(px(if self.page == 4 || self.page == 1 {
                20.
            } else {
                40.
            }));
        let notice = self.session.notice.borrow().clone();
        for text in [&self.offline, &notice] {
            if !text.is_empty() {
                content = content.child(p.alert(text.clone()).mb(px(15.)));
            }
        }
        if let Some(missing) = self.diagnostics["missing"]
            .as_array()
            .filter(|m| !m.is_empty())
        {
            content = content.child(
                p.alert("Install missing Linux tools")
                    .mb(px(15.))
                    .children(missing.iter().filter_map(|v| v.as_str().map(str::to_owned)))
                    .child(p.button("Refresh", "", cx, |s, w, cx| s.check_tools(w, cx))),
            );
        }
        let header = row()
            .justify_between()
            .mb(px(24.))
            .min_h(px(44.))
            .child(title(PAGES[self.page].0, 29.))
            .when(self.page == 0, |d| {
                d.child(p.small(chrono::Local::now().format("%A, %B %-d").to_string()))
            })
            .when(self.page == 1, |d| {
                d.child(
                    p.button("Clear history", "", cx, |s, w, cx| {
                        s.dialog(Modal::DeleteHistory(0), w, cx)
                    })
                    .text_color(rgb(p.danger)),
                )
            });
        content = content.child(header).child(match self.page {
            0 => self.overview(compact, cx),
            1 => self.history(w, cx),
            2 => self.vocabulary(w, cx),
            3 => self.insights(cx),
            _ => self.preferences(w, cx),
        });
        let settings = self.page == 4;
        let history = self.page == 1;
        // Keep settings and virtualized history mounted without layout-shifting page transitions.
        let content = if settings {
            content
                .self_center()
                .flex_initial()
                .min_h_0()
                .into_any_element()
        } else if history {
            content.self_center().flex_1().min_h_0().into_any_element()
        } else {
            content
                .with_animation(
                    ("page", self.page),
                    Animation::new(Duration::from_millis(120)),
                    |d, t| d.opacity(1. - (1. - t).powi(2)),
                )
                .into_any_element()
        };
        // Settings and History manage their own internal scroll areas so headers/tabs stay reachable.
        let main = column().flex_1().min_w_0().h_full().pr(px(15.));
        let main = if settings {
            main.child(content).child(self.save_bar(pad, cx))
        } else if history {
            main.child(content)
        } else {
            main.child(
                div()
                    .id("main")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(column().items_center().child(content)),
            )
        };
        row()
            .size_full()
            .gap_0()
            .child(self.sidebar(compact, cx))
            .child(main)
    }
}

impl Render for Dashboard {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let p = self.palette;
        let body = if !self.loaded {
            let loading = column()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(12.));
            if self.config_error.is_empty() {
                loading
                    .child(gpui_component::spinner::Spinner::new())
                    .child(p.small("Opening Koeji…"))
            } else {
                loading
                    .child(p.alert(self.config_error.clone()))
                    .child(p.button("Retry loading", "refresh-cw", cx, |s, w, cx| s.load(w, cx)))
                    .child(p.link("Quit Koeji", "power", cx, |s, _, _| {
                        s.command(Command::Quit)
                    }))
            }
        } else if self.session.setup_pending.get() {
            self.setup(w, cx)
        } else {
            self.pages(w, cx)
        };
        let mut root = div()
            .size_full()
            .flex()
            .relative()
            .track_focus(&self.focus)
            .font_family(if cfg!(windows) {
                "Segoe UI"
            } else {
                "Noto Sans"
            })
            .text_size(px(15.))
            .line_height(relative(1.5))
            .text_color(rgb(p.text))
            .bg(rgb(p.bg))
            .on_modifiers_changed(cx.listener(|s, e: &ModifiersChangedEvent, _, cx| {
                if matches!(s.modal, Some(Modal::Shortcut(_))) {
                    s.held = dialogs::modifiers(e.modifiers).join("+");
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::key_down))
            .child(body);
        if let Some(modal) = self.modal.clone() {
            root = root.child(self.render_dialog(modal, w, cx));
        }
        let update = (self.loaded
            && !self.session.setup_pending.get()
            && self.config.check_updates
            && !self.sim)
            .then(|| self.update_popup(cx))
            .flatten();
        if !self.toast.is_empty() || update.is_some() {
            let mut stack = column()
                .absolute()
                .bottom(px(16.))
                .left(px(16.))
                .gap(px(10.));
            if !self.toast.is_empty() {
                stack = stack.child(
                    div()
                        .max_w(px(480.))
                        .rounded(px(11.))
                        .py(px(13.))
                        .px(px(19.))
                        .bg(rgb(p.text))
                        .text_color(rgb(p.card))
                        .child(self.toast.clone()),
                );
            }
            if let Some(popup) = update {
                stack = stack.child(popup);
            }
            root = root.child(stack);
        }
        root
    }
}
