use super::*;
use gpui_component::tooltip::Tooltip;

fn bar(i: usize, amplitude: f32, pulse: Option<f32>) -> f32 {
    let i = i as f32;
    let weight =
        ((i * 0.39).sin() * (i * 0.14).cos()).abs() * (i * std::f32::consts::PI / 67.).sin();
    let scale = pulse.map_or(1., |time| {
        0.62 + 0.38 * ((time + i * 0.09) * std::f32::consts::PI / 0.9).cos()
    });
    ((4. + weight * amplitude) * scale) / 100.
}

impl Dashboard {
    pub(super) fn sidebar(&self, compact: bool, cx: &Cx) -> Div {
        let p = self.palette;
        let nav = |label, symbol, action: fn(&mut Dashboard, &mut Window, &mut Cx)| {
            p.button(label, symbol, cx, action)
                .justify_start()
                .gap(px(13.))
                .bg(transparent_black())
                .border_0()
                .text_color(rgb(p.muted))
                .px(px(14.))
                .py(px(11.))
        };
        let mut side = column()
            .h_full()
            .w(px(if compact { 170. } else { 190. }))
            .bg(rgb(p.side))
            .border_r_1()
            .border_color(rgb(if p.dark { 0x2e302d } else { 0xe8e6e0 }))
            .pt(px(28.))
            .pb(px(20.))
            .px(px(if compact { 10. } else { 15. }))
            .gap(px(6.))
            .child(
                row()
                    .ml(px(12.))
                    .mb(px(24.))
                    .gap(px(11.))
                    .child(
                        div()
                            .rounded(px(10.))
                            .bg(rgb(0x263e35))
                            .text_color(rgb(0xfaf7ef))
                            .p(px(5.))
                            .child(icon("audio-lines", 24.)),
                    )
                    .child(title("Koeji", 23.)),
            );
        for (i, (label, symbol)) in PAGES.into_iter().enumerate() {
            side = side.child(
                p.button(label, symbol, cx, move |s, w, cx| {
                    s.navigate(i, s.tab, w, cx)
                })
                .justify_start()
                .gap(px(13.))
                .border_0()
                .py(px(11.))
                .px(px(14.))
                .bg(transparent_black())
                .text_color(rgb(if p.dark { p.muted } else { 0x61645e }))
                .when(self.page == i, |d| {
                    d.bg(rgb(p.selected))
                        .text_color(rgb(p.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                }),
            );
        }
        let (status, color) = if !self.offline.is_empty() {
            ("Offline", p.danger)
        } else if self.status.is_none() {
            ("Connecting…", p.muted)
        } else if self.sim {
            ("Simulator", 0x42a46b)
        } else {
            ("Connected", 0x42a46b)
        };
        side.child(div().flex_1())
            .child(nav(
                if p.dark { "Light mode" } else { "Dark mode" },
                if p.dark { "sun" } else { "moon" },
                |s, w, cx| {
                    let dark = !s.palette.dark;
                    s.theme(dark, w, cx);
                    let sim = s.sim;
                    Self::work(
                        w,
                        cx,
                        move || {
                            History::open(sim)
                                .and_then(|db| db.set("theme", if dark { "dark" } else { "light" }))
                        },
                        |s, result, _, cx| {
                            if let Err(e) = result {
                                s.message(e.to_string(), cx)
                            }
                        },
                    );
                },
            ))
            .child(nav("Quit Koeji", "power", |s, _, _| {
                s.command(Command::Quit)
            }))
            .child(
                row()
                    .mx(px(10.))
                    .mt(px(10.))
                    .pt(px(16.))
                    .px(px(5.))
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                    .child(p.small(status)),
            )
    }

    pub(super) fn overview(&mut self, compact: bool, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let status = self.status.unwrap_or_default();
        let recording = status.state == State::Recording;
        let busy = status.state.busy();
        let label = match self.status.map(|s| s.state) {
            None => "Connecting…",
            Some(State::Idle) => "Ready to dictate",
            Some(State::Ready) if self.sim => "Sample ready",
            Some(state) => state.label(),
        };
        let now = Instant::now();
        let dt = now.duration_since(self.frame).as_secs_f32().min(0.05);
        self.frame = now;
        let target = if recording {
            (f32::from(status.level) * 1.8).min(96.)
        } else {
            88.
        };
        let pulse = (busy && !recording && !cx.reduce_motion())
            .then_some(now.duration_since(self.wave_start()).as_secs_f32());
        if !cx.reduce_motion() && (self.amplitude - target).abs() > 0.1 {
            self.amplitude = target + (self.amplitude - target) * (-dt / 0.05).exp();
            w.request_animation_frame();
        } else {
            self.amplitude = target;
        }
        if pulse.is_some() {
            w.request_animation_frame();
        }
        let wave = row()
            .absolute()
            .right(relative(if compact { -0.08 } else { -0.03 }))
            .top(relative(0.16))
            .w(relative(0.39))
            .h(relative(0.64))
            .justify_between()
            .gap_0()
            .children((0..67).map(|i| {
                div()
                    .w(relative(0.0091))
                    .h(relative(bar(i, self.amplitude, pulse)))
                    .rounded_full()
                    .bg(rgb(0xb0c7b7))
                    .opacity(0.56 * (i as f32 / 29.).min(1.))
            }));
        let binding = self.session.binding.borrow().label.clone();
        let hint = row()
            .gap(px(5.))
            .text_color(rgb(0xd8e8de))
            .text_size(px(13.))
            .min_h(px(26.));
        let hint = if binding.contains(' ') {
            hint.child(binding)
        } else {
            hint.child("Press")
                .child(caps(&binding))
                .child("in any text field to start or stop.")
        };
        let mut actions = row().flex_wrap().mt(px(22.));
        let disabled = self.status.is_none() || (busy && !recording);
        actions = actions.child(
            p.base_button(
                if recording {
                    "Stop dictation"
                } else {
                    "Start dictation"
                },
                if recording { "square" } else { "mic" },
                cx,
                move |s, _, _| {
                    if !disabled {
                        s.command(Command::Toggle)
                    }
                },
            )
            .rounded_full()
            .bg(rgb(0xfaf7ef))
            .border_color(transparent_black())
            .px(px(17.))
            .text_color(rgb(0x173a2a))
            .hover(|d| d.bg(rgb(0xe6ffd5)))
            .when(disabled, |d| d.opacity(0.55)),
        );
        let secondary = |b: Stateful<Div>| {
            b.bg(rgba(0xffffff0c))
                .border_color(rgba(0xffffff35))
                .hover(|d| d.bg(rgba(0xffffff25)))
        };
        if busy {
            actions = actions.child(secondary(
                p.base_button("Cancel", "", cx, |s, _, _| s.command(Command::Cancel)),
            ));
        }
        if matches!(
            status.state,
            State::Ready | State::Failed | State::CleanupFailed | State::MissingTools
        ) {
            actions = actions.child(secondary(p.base_button(
                "Copy transcript",
                "copy",
                cx,
                |s, _, _| s.command(Command::Copy),
            )));
        }
        actions = actions.child(secondary(p.base_button(
            "Change model",
            "",
            cx,
            |s, w, cx| s.navigate(4, 1, w, cx),
        )));
        let profile = &self.config.saved.profile;
        let engine =
            secondary(p.base_button("", "audio-lines", cx, |s, w, cx| s.navigate(4, 1, w, cx)))
                .rounded_full()
                .gap(px(5.))
                .py(px(5.))
                .px(px(10.))
                .text_size(px(12.))
                .text_color(rgb(0xd4f2d8))
                .child(format!("{:?} · {:?}", profile.audio.provider, profile.mode))
                .child(icon("chevron-right", 15.));
        let hero = column()
            .relative()
            .overflow_hidden()
            .rounded(px(15.))
            .bg(rgb(0x23372e))
            .shadow(vec![
                BoxShadow::new(px(0.), px(5.), rgba(0x1736250a).into()).blur_radius(px(14.)),
            ])
            .text_color(rgb(0xf5fff8))
            .px(px(if compact { 20. } else { 24. }))
            .py(px(21.))
            .child(wave)
            .child(row().child(engine))
            .child(
                title(label, 30.)
                    .line_height(px(38.))
                    .max_w(relative(0.85))
                    .my(px(10.)),
            )
            .child(hint)
            .child(actions);
        column()
            .child(hero)
            .child(
                row()
                    .justify_between()
                    .mt(px(24.))
                    .mb(px(12.))
                    .child(title("Recent dictations", 17.))
                    .child(
                        p.link("View all", "", cx, |s, w, cx| s.navigate(1, s.tab, w, cx))
                            .child(icon("arrow-right", 16.)),
                    ),
            )
            .child(self.entries(true, cx))
    }

    fn wave_start(&self) -> Instant {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *START.get_or_init(|| self.frame)
    }

    pub(super) fn history(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        column()
            .gap(px(18.))
            .child(
                self.field(
                    "Search history",
                    "Search original and edited text",
                    self.query.clone(),
                    w,
                    cx,
                )
                .prefix(icon("search", 18.))
                .cleanable(true),
            )
            .child(self.entries(false, cx))
    }

    fn entries(&self, recent: bool, cx: &Cx) -> Div {
        let p = self.palette;
        if self.activity.rows.is_empty() {
            return p
                .card()
                .min_h(px(145.))
                .items_center()
                .justify_center()
                .gap(px(13.))
                .text_color(rgb(p.muted))
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(13.))
                        .bg(rgb(p.soft))
                        .text_color(rgb(p.accent))
                        .child(icon("file-text", 24.)),
                )
                .child(if !recent && !self.query.is_empty() {
                    "No matching transcripts."
                } else {
                    "Your first dictation will appear here."
                });
        }
        column().children(
            self.activity
                .rows
                .iter()
                .take(if recent { 6 } else { usize::MAX })
                .enumerate()
                .map(|(i, e)| {
                    let id = e.id;
                    let text = e.text.clone();
                    let expanded = self.expanded.contains(&id);
                    let actions = row()
                        .gap(px(3.))
                        .child(
                            p.link("", "copy", cx, move |s, _, cx| s.copy(text.clone(), cx))
                                .id(("copy", i))
                                .tooltip(|w, cx| Tooltip::new("Copy transcript").build(w, cx)),
                        )
                        .child(
                            p.link("", "trash-2", cx, move |s, w, cx| {
                                s.dialog(Modal::DeleteHistory(id), w, cx)
                            })
                            .id(("delete", i))
                            .tooltip(|w, cx| Tooltip::new("Delete transcript").build(w, cx)),
                        );
                    column()
                        .pt(px(14.))
                        .pb(px(18.))
                        .gap(px(6.))
                        .when(i != 0, |d| d.border_t_1().border_color(rgb(p.line)))
                        .child(
                            row()
                                .justify_between()
                                .child(p.small(e.details.clone()).flex_1())
                                .child(actions),
                        )
                        .child(e.text.clone())
                        .when(e.raw != e.text, |d| {
                            d.child(
                                row().child(
                                    p.link(
                                        "Original transcript",
                                        if expanded {
                                            "chevron-down"
                                        } else {
                                            "chevron-right"
                                        },
                                        cx,
                                        move |s, _, _| {
                                            if !s.expanded.remove(&id) {
                                                s.expanded.insert(id);
                                            }
                                        },
                                    )
                                    .id(("raw", i)),
                                ),
                            )
                            .when(expanded, |d| {
                                d.child(div().text_color(rgb(p.muted)).child(e.raw.clone()))
                            })
                        })
                }),
        )
    }

    pub(super) fn insights(&self, _: &Cx) -> Div {
        let p = self.palette;
        let grid = &self.activity.grid;
        let today = koeji_core::history::today();
        let words = |days: i64| {
            grid.iter()
                .filter(|d| (0..days).contains(&(today - d.date).num_days()))
                .map(|d| d.words)
                .sum::<u64>()
        };
        let metrics = [
            ("Words today", words(1)),
            ("Last 7 days", words(7)),
            (
                "Active days",
                grid.iter().filter(|d| d.words > 0).count() as u64,
            ),
        ];
        let heatmap = row()
            .gap(px(3.))
            .my(px(22.))
            .children(grid.chunks(7).map(|week| {
                column()
                    .flex_1()
                    .gap(px(3.))
                    .children(week.iter().map(|day| {
                        let level = day.words.checked_ilog10().map(|n| n.min(3) as usize);
                        let color = level.map_or(if p.dark { 0x343734 } else { p.side }, |n| {
                            [0xa6d2af, 0x69b588, 0x358360, 0x135638][n]
                        });
                        let label = format!("{} · {} words", day.date, day.words);
                        div()
                            .id(SharedString::from(label.clone()))
                            .w_full()
                            .aspect_ratio(1.)
                            .rounded(px(2.))
                            .bg(rgb(color))
                            .tooltip(move |w, cx| Tooltip::new(label.clone()).build(w, cx))
                    }))
            }));
        column()
            .gap(px(18.))
            .child(row().gap(px(14.)).children(metrics.map(|(label, value)| {
                p.card()
                    .flex_1()
                    .child(p.small(label))
                    .child(title(value.to_string(), 32.).mt(px(8.)))
            })))
            .child(
                p.card()
                    .child(
                        row()
                            .justify_between()
                            .child(title("Dictation activity", 17.))
                            .child(format!("{} words", words(364))),
                    )
                    .child(heatmap)
                    .child(
                        row()
                            .justify_between()
                            .child(p.small("52 weeks"))
                            .child(p.small(format!(
                                "Stored locally for {} days",
                                self.config.saved.days
                            ))),
                    ),
            )
            .child(
                div()
                    .text_color(rgb(p.muted))
                    .child("Counts reflect transcripts still saved on this device."),
            )
    }

    pub(super) fn update_preview(&mut self, cx: &App) {
        let text = self
            .fields
            .get("Test phrase")
            .map(|f| f.read(cx).value())
            .unwrap_or_default();
        self.preview = Rules::parse(&serde_json::to_string(&self.config.rules).unwrap())
            .map(|r| r.expand(&text).text)
            .unwrap_or_else(|e| e);
    }

    pub(super) fn vocabulary(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let mut rules = p.card().p_0().my(px(20.));
        if self.config.rules.is_empty() {
            rules = rules
                .min_h(px(145.))
                .items_center()
                .justify_center()
                .text_color(rgb(p.muted))
                .child("Add a spelling correction or a phrase that expands to saved text.");
        }
        for (i, rule) in self.config.rules.iter().enumerate() {
            let kind = rule.kind.clone();
            rules = rules.child(
                row()
                    .p(px(14.))
                    .when(i != 0, |d| d.border_t_1().border_color(rgb(p.line)))
                    .child(title(rule.trigger.clone(), 15.).flex_1())
                    .child(icon("arrow-right", 18.))
                    .child(div().w(relative(0.38)).child(rule.replacement.clone()))
                    .child(p.small(format!("{kind:?}").to_lowercase()))
                    .child(
                        p.link("", "pencil", cx, move |s, w, cx| {
                            s.dialog(Modal::Rule(kind.clone(), Some(i)), w, cx)
                        })
                        .id(("edit", i)),
                    )
                    .child(
                        p.link("", "trash-2", cx, move |s, w, cx| {
                            s.dialog(Modal::DeleteRule(i), w, cx)
                        })
                        .id(("remove", i)),
                    ),
            );
        }
        column()
            .child(
                div()
                    .mb(px(18.))
                    .text_color(rgb(p.muted))
                    .child("Rules apply after transcription, before AI rewriting."),
            )
            .child(
                row()
                    .child(p.primary("Dictionary word", "plus", cx, |s, w, cx| {
                        s.dialog(Modal::Rule(Kind::Dictionary, None), w, cx)
                    }))
                    .child(p.button("Snippet", "plus", cx, |s, w, cx| {
                        s.dialog(Modal::Rule(Kind::Snippet, None), w, cx)
                    })),
            )
            .child(rules)
            .child(
                p.card()
                    .gap(px(12.))
                    .child(title("Try your rules", 17.))
                    .child(self.field(
                        "Test phrase",
                        "Type a sentence to preview replacements",
                        String::new(),
                        w,
                        cx,
                    ))
                    .child(self.preview.clone()),
            )
    }
}

#[core::prelude::v1::test]
fn waveform_range_and_cycle() {
    for i in 0..67 {
        assert!((0.04..=1.).contains(&bar(i, 96., None)));
        assert!((bar(i, 88., Some(0.)) - bar(i, 88., Some(1.8))).abs() < 0.00001);
    }
}
