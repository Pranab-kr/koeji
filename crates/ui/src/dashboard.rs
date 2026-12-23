mod editor;
use cpal::traits::{DeviceTrait, HostTrait};
use editor::Editor;
use gpui::{prelude::*, *};
use koeji_core::{
    Command, Snapshot,
    history::{Day, Entry, History, now, today},
    ipc,
};
use std::time::Duration;

const MINT: u32 = 0x8bedca;
const MUTED: u32 = 0xabb4c4;
const CARD: u32 = 0x20252f;
const RED: u32 = 0xff998d;

#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Clear,
    Delete(i64),
    Retain(i64),
}
pub struct Dashboard {
    editor: Editor,
    focus: FocusHandle,
    db: Option<History>,
    snapshot: Option<Snapshot>,
    sim: bool,
    rows: Vec<Entry>,
    days: Vec<Day>,
    revision: i64,
    query: String,
    settings: bool,
    confirm: Option<Confirm>,
    note: String,
    mics: Vec<String>,
    page: usize,
    detail: String,
}

fn line() -> Div {
    div().flex().items_center().gap_2()
}
fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .bg(rgb(CARD))
        .p_4()
        .rounded_xl()
}
fn hint(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(rgb(MUTED)).child(text.into())
}

impl Dashboard {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let snapshot = ipc::send(Command::Status).ok();
        let sim = snapshot.is_some_and(|s| s.simulated);
        let mut view = Self {
            editor: Editor::default(),
            focus,
            db: History::open(sim).ok(),
            snapshot,
            sim,
            rows: vec![],
            days: vec![],
            revision: -1,
            query: String::new(),
            settings: false,
            confirm: None,
            note: String::new(),
            mics: vec![String::new()],
            page: 0,
            detail: String::new(),
        };
        view.refresh();
        cx.spawn(async move |this, cx| {
            let mut day = today();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(800))
                    .await;
                let snapshot = ipc::send(Command::Status).ok();
                if this
                    .update(cx, |d, cx| {
                        if let Some(s) = snapshot
                            && s.simulated != d.sim
                        {
                            d.sim = s.simulated;
                            d.db = History::open(d.sim).ok();
                            d.load_editor();
                            d.confirm = None;
                            d.query.clear();
                            d.refresh();
                        }
                        if d.snapshot != snapshot {
                            d.snapshot = snapshot;
                            cx.notify();
                        }
                        let changed_day = day != today();
                        if changed_day {
                            day = today();
                            if let Some(db) = &d.db {
                                let _ = db.prune(now());
                            }
                        }
                        if d.db
                            .as_ref()
                            .is_some_and(|db| db.revision().ok() != Some(d.revision))
                            || changed_day
                        {
                            d.refresh();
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
        view
    }
    fn refresh(&mut self) {
        self.detail.clear();
        self.rows.clear();
        self.days.clear();
        if let Some(db) = &self.db {
            self.revision = db.revision().unwrap_or(-1);
            if let (Ok(rows), Ok(days)) = (db.search(&self.query), db.grid(today())) {
                self.rows = rows;
                self.days = days;
                self.page = self.page.min(self.rows.len().saturating_sub(1) / 10);
                return;
            }
        }
        self.note = "History unavailable. Check your local storage.".into();
    }
    fn action(
        &self,
        cx: &mut Context<Self>,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        color: u32,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .rounded_md()
            .px_3()
            .py_1()
            .text_sm()
            .cursor_pointer()
            .bg(rgb(0x303744))
            .text_color(rgb(color))
            .hover(|s| s.bg(rgb(0x424d5d)))
            .child(label.into())
            .on_click(cx.listener(move |d, _, _, cx| {
                d.note.clear();
                run(d, cx);
                cx.notify()
            }))
    }
    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &e.keystroke;
        if self.settings && self.confirm.is_none() && self.editor.input(key, cx) {
            cx.notify();
            return;
        }
        if key.key == "escape" {
            self.confirm = None;
            self.query.clear();
        } else if self.settings || self.confirm.is_some() {
            return;
        } else if key.key == "backspace" {
            self.query.pop();
        } else if key.modifiers.control && key.key == "v" {
            if let Some(s) = cx.read_from_clipboard().and_then(|v| v.text()) {
                self.query.push_str(&s)
            }
        } else if !key.modifiers.control && !key.modifiers.alt {
            if key.key == "space" {
                self.query.push(' ')
            } else if let Some(c) = &key.key_char {
                self.query.push_str(c)
            } else if key.key.chars().count() == 1 {
                self.query.push_str(&key.key)
            } else {
                return;
            }
        } else {
            return;
        }
        self.page = 0;
        if let Some(db) = &self.db {
            self.rows = db.search(&self.query).unwrap_or_default();
        }
        cx.notify();
    }
    fn value(&self, key: &str, default: &str) -> String {
        self.db
            .as_ref()
            .and_then(|db| db.get(key).ok().flatten())
            .unwrap_or_else(|| default.into())
    }
    fn setting(
        &self,
        cx: &mut Context<Self>,
        key: &'static str,
        name: &'static str,
        choices: Vec<String>,
    ) -> Div {
        let value = self.value(key, &choices[0]);
        let index = choices.iter().position(|s| *s == value).unwrap_or(0);
        let display = match value.as_str() {
            "" => "System default",
            "0" => "Raw",
            "1" => "Clean",
            s => s,
        };
        line().justify_between().child(name).child(self.action(
            cx,
            key,
            format!("{display}   ›"),
            MINT,
            move |d, _| {
                let next = &choices[(index + 1) % choices.len()];
                if let Some(db) = &d.db {
                    d.note = if db.set(key, next).is_err() {
                        "Could not save settings"
                    } else if key == "shortcut" {
                        "Restart the daemon to register your shortcut"
                    } else {
                        "Saved for the next recording"
                    }
                    .into();
                    d.refresh();
                }
            },
        ))
    }
    fn preferences(&self, cx: &mut Context<Self>) -> Div {
        let choices = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
        let current = self.value("days", "30");
        let mut retention = line().child(div().flex_1().child("Keep transcripts for"));
        for days in [7, 30, 90, 365] {
            let selected = current == days.to_string();
            retention = retention.child(self.action(
                cx,
                ("days", days as usize),
                format!("{days} days"),
                if selected { MINT } else { MUTED },
                move |d, _| {
                    if !selected {
                        d.confirm = Some(Confirm::Retain(days))
                    }
                },
            ));
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card()
                    .child("Capture")
                    .child(self.setting(cx, "mic", "Microphone", self.mics.clone()))
                    .when(cfg!(windows), |c| {
                        c.child(self.setting(
                            cx,
                            "shortcut",
                            "Shortcut · restart required",
                            choices(&["Ctrl+Alt+K", "Ctrl+Shift+J", "Ctrl+Alt+D", "Alt+Shift+K"]),
                        ))
                    })
                    .when(cfg!(target_os = "linux"), |c| {
                        c.child(hint(
                            "Bind koeji toggle to a shortcut in Hyprland or KDE System Settings.",
                        ))
                    }),
            )
            .child(self.providers(cx))
            .child(self.phrases(cx))
            .child(
                card().child("Local history").child(retention).child(
                    line()
                        .justify_between()
                        .child(hint(
                            "Audio is never stored. Clearing text also clears activity.",
                        ))
                        .child(self.action(cx, "clear", "Clear all history", RED, |d, _| {
                            d.confirm = Some(Confirm::Clear)
                        })),
                ),
            )
    }
    fn activity(&self, cx: &mut Context<Self>) -> Div {
        let sum = self.days.iter().map(|d| d.words).sum::<u64>();
        let end = today();
        let grid = div()
            .flex()
            .gap(px(3.))
            .children(self.days.chunks(7).enumerate().map(|(i, week)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .children(week.iter().enumerate().map(|(j, d)| {
                        let color = if d.date > end {
                            CARD
                        } else {
                            match d.words {
                                0 => 0x343c48,
                                1..=49 => 0x285e59,
                                50..=199 => 0x318a76,
                                200..=499 => 0x4cbd9d,
                                _ => MINT,
                            }
                        };
                        let label = format!("{}   ·   {} words", d.date, d.words);
                        div()
                            .id(("day", i * 7 + j))
                            .size(px(11.))
                            .rounded(px(2.))
                            .bg(rgb(color))
                            .on_hover(cx.listener(move |view, hover, _, cx| {
                                if *hover {
                                    view.detail = label.clone();
                                    cx.notify()
                                }
                            }))
                    }))
            }));
        let mut months = div().flex().gap(px(3.));
        for week in self.days.chunks(7) {
            let month = week
                .iter()
                .find(|day| day.date.format("%d").to_string() == "01")
                .map(|day| day.date.format("%b").to_string())
                .unwrap_or_default();
            months = months.child(
                div()
                    .w(px(11.))
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(month),
            );
        }
        card()
            .child(
                line()
                    .justify_between()
                    .child(format!("{sum} words   /   52 weeks"))
                    .child(hint(self.detail.clone())),
            )
            .child(months)
            .child(grid)
            .child(hint(format!(
                "Last {} days retained. Older dates and deleted transcripts contribute no words.",
                self.value("days", "30")
            )))
    }
    fn entry(&self, cx: &mut Context<Self>, e: &Entry) -> Div {
        let id = e.id as usize;
        let copy = |raw: bool| {
            move |d: &mut Self, cx: &mut Context<Self>| {
                if let Some(e) = d.rows.iter().find(|r| r.id as usize == id) {
                    cx.write_to_clipboard(ClipboardItem::new_string(if raw {
                        e.raw.clone()
                    } else {
                        e.text.clone()
                    }));
                    d.note = "Copied to clipboard".into();
                }
            }
        };
        card()
            .child(hint(e.details.clone()))
            .child(e.text.clone())
            .when(e.raw != e.text, |d| {
                d.child(hint(format!("Raw   ·   {}", e.raw)))
            })
            .child(
                line()
                    .child(self.action(cx, ("copy", id), "Copy final", MINT, copy(false)))
                    .child(self.action(cx, ("raw", id), "Copy raw", MUTED, copy(true)))
                    .child(self.action(cx, ("delete", id), "Delete", RED, move |d, _| {
                        d.confirm = Some(Confirm::Delete(id as i64))
                    })),
            )
    }
    fn history(&self, cx: &mut Context<Self>) -> Div {
        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.activity(cx))
            .child(
                line()
                    .child(div().flex_1().bg(rgb(CARD)).rounded_md().p_2().child(
                        if self.query.is_empty() {
                            "Type to search raw and final text…".to_string()
                        } else {
                            format!("Search    {}│", self.query)
                        },
                    ))
                    .child(hint(if self.rows.len() == 1 {
                        "1 result".into()
                    } else {
                        format!("{} results", self.rows.len())
                    }))
                    .child(self.action(cx, "reset", "Reset", MUTED, |d, _| {
                        d.query.clear();
                        d.page = 0;
                        d.refresh()
                    })),
            );
        if self.rows.is_empty() {
            body = body.child(card().child(if self.query.is_empty() {
                "Your next dictation will appear here."
            } else {
                "No matching transcripts."
            }));
        }
        for e in self.rows.iter().skip(self.page * 10).take(10) {
            body = body.child(self.entry(cx, e));
        }
        body.child(
            line()
                .when(self.page > 0, |d| {
                    d.child(self.action(cx, "prev", "Newer", MINT, |v, _| v.page -= 1))
                })
                .when((self.page + 1) * 10 < self.rows.len(), |d| {
                    d.child(self.action(cx, "next", "Older", MINT, |v, _| v.page += 1))
                }),
        )
    }
}
impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = match self.snapshot {
            None => "Offline",
            Some(s) if s.simulated => "Simulator",
            Some(s) => s.state.label(),
        };
        let mut view = div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .font_family(if cfg!(windows) {
                "Segoe UI"
            } else {
                "sans-serif"
            })
            .text_color(rgb(0xf1f5fc))
            .text_size(px(15.))
            .bg(rgb(0x141821))
            .flex()
            .flex_col()
            .p_5()
            .gap_3()
            .child(
                line()
                    .child(div().text_2xl().text_color(rgb(MINT)).child("Koeji"))
                    .child(div().flex_1().child(hint(status)))
                    .when_some(self.snapshot, |row, s| {
                        row.when(
                            !s.state.busy() || s.state == koeji_core::State::Recording,
                            |r| {
                                r.child(self.action(
                                    cx,
                                    "toggle",
                                    if s.state.busy() { "Stop" } else { "Start" },
                                    MINT,
                                    |d, _| d.snapshot = ipc::send(Command::Toggle).ok(),
                                ))
                            },
                        )
                        .when(s.state.busy(), |r| {
                            r.child(self.action(cx, "cancel-session", "Cancel", RED, |d, _| {
                                d.snapshot = ipc::send(Command::Cancel).ok()
                            }))
                        })
                    })
                    .child(self.action(
                        cx,
                        "history",
                        "History",
                        if !self.settings { MINT } else { MUTED },
                        |d, _| {
                            d.settings = false;
                            d.confirm = None;
                            d.refresh()
                        },
                    ))
                    .child(self.action(
                        cx,
                        "settings",
                        "Settings",
                        if self.settings { MINT } else { MUTED },
                        |d, _| {
                            d.settings = true;
                            d.load_editor();
                            d.confirm = None;
                            d.mics.truncate(1);
                            if let Ok(devices) = cpal::default_host().input_devices() {
                                d.mics
                                    .extend(devices.filter_map(|device| device.name().ok()));
                            }
                        },
                    )),
            );
        if !self.note.is_empty() {
            view = view.child(hint(self.note.clone()))
        }
        if let Some(action) = self.confirm {
            let message = match action {
                Confirm::Clear => {
                    "Permanently delete all transcripts, activity and Copy last?".into()
                }
                Confirm::Delete(_) => "Permanently delete this transcript?".into(),
                Confirm::Retain(n) => {
                    format!("Keep {n} days? Older transcripts will be deleted immediately.")
                }
            };
            return view.child(
                card().child(message).child(
                    line()
                        .child(self.action(cx, "cancel", "Cancel", MUTED, |d, _| d.confirm = None))
                        .child(self.action(cx, "confirm", "Confirm", RED, move |d, _| {
                            d.confirm = None;
                            if let Some(db) = &d.db {
                                let result = match action {
                                    Confirm::Clear => db.clear(),
                                    Confirm::Delete(id) => db.delete(id),
                                    Confirm::Retain(n) => db.retain(n, now()),
                                };
                                d.note = if result.is_ok() {
                                    "History updated"
                                } else {
                                    "Unable to update history"
                                }
                                .into();
                                if action == Confirm::Clear {
                                    d.query.clear();
                                }
                                d.refresh();
                            }
                        })),
                ),
            );
        }
        view.child(
            div()
                .id(("scroll", self.page + usize::from(self.settings) * 100000))
                .flex_1()
                .overflow_y_scroll()
                .child(if self.settings {
                    self.preferences(cx)
                } else {
                    self.history(cx)
                }),
        )
    }
}
