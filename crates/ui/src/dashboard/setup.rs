use super::*;
use gpui_component::scroll::Scrollbar;

impl Dashboard {
    // Steps two and three reuse the transcription and rewrite tabs' draft.
    fn begin_setup(&mut self, local: bool, w: &mut Window, cx: &mut Cx) {
        if local != (self.draft.profile.audio.provider == Provider::Local) {
            self.reset(w, cx);
            if local {
                self.draft.profile.audio = Stage::new(Provider::Local, true);
            }
        }
        self.navigate(4, 1, w, cx);
    }

    fn next_step(&mut self, w: &mut Window, cx: &mut Cx) {
        let profile = &mut self.draft.profile;
        let audio = &mut profile.audio;
        audio.model = audio.model.trim().into();
        audio.endpoint = audio.endpoint.trim().into();
        if let Err(error) =
            settings::validate_transcription(audio, &self.keys[0], &self.config.credentials)
        {
            self.error = error;
            return;
        }
        if profile.mode == Mode::Raw {
            profile.rewrite = Stage::new(audio.provider, false);
            self.manual[1] = profile.rewrite.model.is_empty();
            self.keys[1].clear();
        }
        self.error.clear();
        self.navigate(4, 2, w, cx);
    }

    fn welcome(&self, cx: &Cx) -> Div {
        let p = self.palette;
        let option = |local, name: &'static str, symbol, description: &'static str| {
            p.button("", "", cx, move |s, w, cx| s.begin_setup(local, w, cx))
                .id(name)
                .aria_label(name)
                .justify_start()
                .whitespace_normal()
                .font_weight(FontWeight::NORMAL)
                .gap(px(16.))
                .p(px(20.))
                .rounded(px(15.))
                .child(
                    div()
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(rgb(p.soft))
                        .text_color(rgb(p.accent))
                        .child(icon(symbol, 24.)),
                )
                .child(
                    column()
                        .flex_1()
                        .gap(px(4.))
                        .child(title(name, 18.))
                        .child(p.small(description)),
                )
                .child(icon("chevron-right", 20.))
        };
        column()
            .gap(px(14.))
            .child(
                column().gap(px(8.)).mb(px(12.))
                    .child(title("Welcome to Koeji", 32.))
                    .child("Dictate into any text field. Where should Koeji transcribe your recordings?"),
            )
            .child(option(true, "Local", "monitor", "Keep audio on this device. Download a model once to dictate offline."))
            .child(option(false, "Cloud", "cloud", "Send audio to a provider like Groq, OpenAI or Gemini using your API key."))
            .child(row().justify_between()
                .child(p.link("Quit Koeji", "power", cx, |s, _, _| s.command(Command::Quit)))
                .child(p.link("Set up later", "", cx, |s, w, cx| {
                    s.session.setup_pending.set(false);
                    s.reset(w, cx);
                    s.message("Choose a provider in Settings → Transcription.", cx);
                })))
    }

    fn configure(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let rewrite = self.tab == 2;
        let compact = w.viewport_size().height <= px(620.);
        let (heading, hint) = if rewrite {
            (
                "Post-processing",
                "Keep your words as spoken or choose a model to edit the transcript before pasting.",
            )
        } else if self.draft.profile.audio.provider == Provider::Local {
            (
                "Local transcription",
                "Whisper Base is a good starting point for most languages.",
            )
        } else {
            (
                "Cloud transcription",
                "Choose the provider that will receive your recordings.",
            )
        };
        let controls = if rewrite {
            self.rewrite_fields(w, cx)
        } else {
            self.provider_fields(w, cx)
        };
        let fields = div()
            .id("setup-fields")
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(controls.p(px(12.)));
        let mut panel = column()
            .flex_initial()
            .min_h_0()
            .gap(px(if compact { 10. } else { 16. }))
            .child(
                column()
                    .gap(px(5.))
                    .child(title(heading, if compact { 22. } else { 26. }))
                    .when(!compact || self.error.is_empty(), |d| {
                        d.child(p.small(hint))
                    }),
            )
            .child(
                p.card().p(px(10.)).flex_initial().min_h_0().child(
                    column()
                        .relative()
                        .flex_initial()
                        .min_h_0()
                        .child(fields)
                        .child(Scrollbar::vertical(&self.scroll)),
                ),
            );
        if !self.error.is_empty() {
            panel = panel.child(p.alert(self.error.clone()));
        }
        if !self.progress.is_empty() {
            return panel.child(
                row()
                    .min_h(px(42.))
                    .child(gpui_component::spinner::Spinner::new())
                    .child(self.progress.clone()),
            );
        }
        let mut actions = row()
            .child(p.button("Back", "arrow-left", cx, move |s, w, cx| {
                s.error.clear();
                if rewrite {
                    s.navigate(4, 1, w, cx);
                } else {
                    s.navigate(0, 0, w, cx);
                }
            }))
            .child(div().flex_1());
        if !rewrite {
            return panel.child(
                actions.child(
                    p.primary("Next", "", cx, |s, w, cx| s.next_step(w, cx))
                        .child(icon("arrow-right", 16.)),
                ),
            );
        }
        let missing = self.missing_models();
        let (label, symbol) = if missing > 0 {
            actions = actions.child(p.small(if missing == 1 {
                "1 model to download"
            } else {
                "2 models to download"
            }));
            ("Download & finish", "download")
        } else {
            ("Finish setup", "check")
        };
        panel.child(actions.child(p.primary(label, symbol, cx, |s, w, cx| s.save(w, cx))))
    }

    pub(super) fn setup(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let welcome = self.tab == 0;
        let compact = w.viewport_size().height <= px(620.);
        let header = row()
            .child(
                div()
                    .p(px(5.))
                    .rounded(px(10.))
                    .bg(rgb(0x263e35))
                    .text_color(rgb(0xfaf7ef))
                    .child(icon("audio-lines", 24.)),
            )
            .child(title("Koeji", 22.))
            .child(div().flex_1())
            .child(self.palette.small(format!("Step {} of 3", self.tab + 1)));
        let body = if welcome {
            self.welcome(cx)
        } else {
            self.configure(w, cx)
        };
        column()
            .size_full()
            .items_center()
            .justify_center()
            .p(px(if compact { 16. } else { 24. }))
            .child(
                column()
                    .w_full()
                    .max_w(px(620.))
                    .flex_initial()
                    .min_h_0()
                    .gap(px(if compact { 12. } else { 22. }))
                    .child(header)
                    .child(body),
            )
    }
}
