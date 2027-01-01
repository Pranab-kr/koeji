use super::*;
use gpui_component::scroll::Scrollbar;
use profile::{Acceleration, KeepWarm};

const TIMES: [(KeepWarm, &str); 6] = [
    (KeepWarm::Off, "Unload immediately"),
    (KeepWarm::FiveMinutes, "5 minutes (default)"),
    (KeepWarm::FifteenMinutes, "15 minutes"),
    (KeepWarm::ThirtyMinutes, "30 minutes"),
    (KeepWarm::OneHour, "1 hour"),
    (KeepWarm::UntilQuit, "Until I quit Koeji"),
];
const PROCESSORS: [(Acceleration, &str); 2] = [
    (Acceleration::Auto, "Automatic (recommended)"),
    (Acceleration::Cpu, "CPU only"),
];

const GUIDES: [(&str, &str, &str); 5] = [
    (
        "Hyprland Lua",
        "Open ~/.config/hypr/hyprland.lua.",
        r#"hl.bind("CTRL + ALT + K", hl.dsp.exec_cmd("koeji toggle"))"#,
    ),
    (
        "Hyprland legacy",
        "Open ~/.config/hypr/hyprland.conf.",
        "bind = CTRL ALT, K, exec, koeji toggle",
    ),
    (
        "Niri",
        "Open ~/.config/niri/config.kdl and find the binds block.",
        r#"Ctrl+Alt+K { spawn "koeji" "toggle"; }"#,
    ),
    (
        "Sway",
        "Open ~/.config/sway/config.",
        "bindsym Ctrl+Mod1+k exec koeji toggle",
    ),
    (
        "Wayland",
        "Open the keyboard shortcuts panel for your desktop.",
        "koeji toggle",
    ),
];
const PROVIDERS: [(Provider, &str, &str); 5] = [
    (Provider::Groq, "Groq", "groq"),
    (Provider::OpenAI, "OpenAI", "openai"),
    (Provider::Gemini, "Gemini", "gemini"),
    (Provider::Compatible, "OpenAI compatible", "code-xml"),
    (Provider::Local, "Local", "monitor"),
];
const MODES: [Mode; 4] = [Mode::Raw, Mode::Clean, Mode::Structured, Mode::Custom];

fn local_choices(audio: bool, mode: Mode) -> Vec<Choice> {
    if audio {
        vec![
            Choice::new("ggml-base.bin", "Whisper Base · Multilingual", "layers").size(148),
            Choice::new(profile::PARAKEET, "Parakeet TDT · 0.6B v3", "layers").size(672),
        ]
    } else {
        let mut choices = vec![];
        if mode == Mode::Clean {
            choices.push(Choice::new(profile::OPENWHISPR, "OpenWhispr · 0.8B", "layers").size(529));
            choices.push(
                Choice::new(profile::SPEAKOFLOW, "SpeakoFlow Mini · 0.8B", "layers").size(542),
            );
        }
        choices.push(Choice::new(profile::QWEN, "Qwen 3.5 · 0.8B", "layers").size(533));
        choices
    }
}

fn speech(id: &str) -> bool {
    let id = id.to_lowercase();
    ["whisper", "transcrib", "speech-to-text", "asr"]
        .iter()
        .any(|s| id.contains(s))
}

impl Dashboard {
    pub(super) fn reset(&mut self, w: &mut Window, cx: &mut Cx) {
        self.draft = self.config.saved.clone();
        self.keys = Default::default();
        self.manual = [
            self.draft.profile.audio.model.is_empty(),
            self.draft.profile.rewrite.model.is_empty(),
        ];
        self.error.clear();
        self.areas.remove("Instructions");
        self.pickers.clear();
        self.lookup(false, w, cx);
    }

    fn stage(&self) -> &Stage {
        if self.tab == 1 {
            &self.draft.profile.audio
        } else {
            &self.draft.profile.rewrite
        }
    }
    fn stage_mut(&mut self) -> &mut Stage {
        if self.tab == 1 {
            &mut self.draft.profile.audio
        } else {
            &mut self.draft.profile.rewrite
        }
    }
    fn saved_stage(&self) -> &Stage {
        if self.tab == 1 {
            &self.config.saved.profile.audio
        } else {
            &self.config.saved.profile.rewrite
        }
    }
    pub(super) fn choose(&mut self, label: &str, value: &str, w: &mut Window, cx: &mut Cx) {
        self.error.clear();
        match label {
            "Microphone" => self.draft.mic = value.into(),
            "Hardware acceleration" => {
                if let Some((id, _)) = PROCESSORS
                    .into_iter()
                    .find(|(id, _)| format!("{id:?}") == value)
                {
                    self.draft.profile.acceleration = id;
                }
            }
            "Keep models loaded after dictation" => {
                if let Some((id, _)) = TIMES.into_iter().find(|(id, _)| format!("{id:?}") == value)
                {
                    self.draft.profile.keep_warm = id;
                }
            }
            "Wayland shortcut guide" => {
                self.guide = GUIDES.iter().position(|g| g.0 == value).unwrap_or(4)
            }
            "Keep transcripts for" => {
                if let Ok(n) = value.parse() {
                    self.draft.days = n;
                }
            }
            "Rewrite style" => {
                if let Some(mode) = MODES.into_iter().find(|m| format!("{m:?}") == value) {
                    self.draft.profile.set_mode(mode);
                    self.areas.remove("Instructions");
                    self.lookup(false, w, cx);
                }
            }
            "Provider" => {
                let Some((provider, _, _)) = PROVIDERS
                    .into_iter()
                    .find(|(p, _, _)| format!("{p:?}") == value)
                else {
                    return;
                };
                if self.stage().provider == provider {
                    return;
                }
                let next = if self.saved_stage().provider == provider {
                    self.saved_stage().clone()
                } else {
                    Stage::new(provider, self.tab == 1)
                };
                self.manual[self.tab - 1] = next.model.is_empty();
                *self.stage_mut() = next;
                if self.tab == 2 {
                    self.draft.profile.set_mode(self.draft.profile.mode);
                } else if self.session.setup_pending.get() {
                    // Changing transcription starts a new provider choice for step three.
                    self.draft.profile.set_mode(Mode::Raw);
                    self.keys[1].clear();
                }
                self.keys[self.tab - 1].clear();
                self.lookup(false, w, cx);
            }
            "Model" => {
                self.manual[self.tab - 1] = value.is_empty();
                if !value.is_empty() {
                    self.stage_mut().model = value.into();
                }
                self.fields.remove("Custom model ID");
            }
            _ => (),
        }
    }

    pub(super) fn edit_cloud(&mut self, label: &str, value: String, w: &mut Window, cx: &mut Cx) {
        self.error.clear();
        let i = self.tab - 1;
        match label {
            "API key" => self.keys[i] = value,
            "Full endpoint" => {
                self.stage_mut().endpoint = value;
                self.keys[i].clear();
                self.fields.remove("API key");
            }
            _ => {
                self.stage_mut().model = value;
                return;
            }
        }
        self.fetch(false, w, cx);
    }

    pub(super) fn lookup(&mut self, force: bool, w: &mut Window, cx: &mut Cx) {
        for label in ["API key", "Full endpoint", "Custom model ID"] {
            self.fields.remove(label);
        }
        self.fetch(force, w, cx);
    }

    fn shares_transcription_key(&self) -> bool {
        self.session.setup_pending.get()
            && self.tab == 2
            && self.stage().provider == self.draft.profile.audio.provider
            && matches!(
                self.stage().provider,
                Provider::Groq | Provider::OpenAI | Provider::Gemini
            )
    }

    fn fetch(&mut self, force: bool, w: &mut Window, cx: &mut Cx) {
        self.lookup_id += 1;
        self.catalog.clear();
        self.lookup_note.clear();
        if self.page != 4
            || !matches!(self.tab, 1 | 2)
            || self.stage().provider == Provider::Local
            || (self.tab == 2 && self.draft.profile.mode == Mode::Raw)
        {
            return;
        }
        let mut stage = self.stage().clone();
        stage.endpoint = stage.endpoint.trim().into();
        let audio = self.tab == 1;
        let info = &self.config.credentials[provider::service(stage.provider, audio)];
        let saved = stage.provider != Provider::Compatible
            || (self.saved_stage().provider == stage.provider
                && self.saved_stage().endpoint == stage.endpoint);
        let key = self.keys[if self.shares_transcription_key() {
            0
        } else {
            self.tab - 1
        }]
        .clone();
        if !force
            && key.trim().is_empty()
            && (self.session.setup_pending.get()
                || !saved
                || (info["env"].is_null() && info["saved"].is_null()))
        {
            return;
        }
        let sim = self.sim;
        let id = self.lookup_id;
        self.lookup_note = "Loading models…".into();
        cx.spawn_in(w, async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(if force {
                    0
                } else if key.is_empty() {
                    150
                } else {
                    500
                }))
                .await;
            if view.read_with(cx, |s, _| s.lookup_id != id).unwrap_or(true) {
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move { block_on(settings::models(stage, audio, key, sim)) })
                .await;
            let _ = view.update_in(cx, |this, _, cx| {
                if id != this.lookup_id {
                    return;
                }
                match result {
                    Ok(mut list) => {
                        list.sort_by_key(|s| speech(s) != audio);
                        this.lookup_note = format!(
                            "{} models available. Choose one that supports {}.",
                            list.len(),
                            if audio {
                                "audio transcription"
                            } else {
                                "text generation"
                            }
                        );
                        this.catalog = list;
                    }
                    Err(e) => this.lookup_note = format!("{e}. You can enter a custom model ID."),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn preferences(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let mut tabs = row()
            .gap(px(4.))
            .p(px(4.))
            .rounded(px(12.))
            .mb(px(18.))
            .bg(rgb(if p.dark { 0x111211 } else { 0xecece7 }));
        for (i, label) in TABS.into_iter().enumerate() {
            tabs = tabs.child(
                p.button(label, "", cx, move |s, w, cx| s.navigate(4, i, w, cx))
                    .id(("tab", i))
                    .flex_1()
                    .min_w_0()
                    .py(px(8.))
                    .px(px(2.))
                    .h(px(40.))
                    .border_0()
                    .bg(transparent_black())
                    .text_color(rgb(p.muted))
                    .text_size(px(if w.viewport_size().width <= px(910.) {
                        13.
                    } else {
                        15.
                    }))
                    .when(self.tab == i, |d| {
                        d.bg(rgb(if p.dark { 0x343734 } else { p.card }))
                            .text_color(rgb(p.accent))
                            .shadow_sm()
                    }),
            );
        }
        let mut card = column().gap(px(23.)).text_size(px(14.)).child(title(
            if self.tab == 3 {
                "Local history"
            } else {
                TABS[self.tab]
            },
            17.,
        ));
        card = match self.tab {
            0 => card.child(self.recording(w, cx)),
            1 => card.child(self.provider_fields(w, cx)),
            2 => card.child(self.rewrite_fields(w, cx)),
            4 => card.child(self.models(w, cx)),
            _ => {
                let days = [7, 30, 90, 365]
                    .into_iter()
                    .map(|n| Choice::new(n.to_string(), format!("{n} days"), "clock"))
                    .collect();
                let keep = self.picker(
                    "Keep transcripts for",
                    self.draft.days.to_string(),
                    days,
                    w,
                    cx,
                );
                card.child(keep).child(p.small(
                    "Older transcripts are removed automatically. History is stored unencrypted on this device.",
                ))
            }
        };
        // Keep the rounded border outside the rectangular scroll clip.
        let fields = div()
            .id("settings-fields")
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(card.px(px(12.)).py(px(10.)));
        let panel = p.card().flex_initial().min_h_0().p(px(12.)).child(
            column()
                .relative()
                .flex_initial()
                .min_h_0()
                .child(fields)
                .child(Scrollbar::vertical(&self.scroll)),
        );
        column().flex_initial().min_h_0().child(tabs).child(panel)
    }

    pub(super) fn update_popup(&self, cx: &Cx) -> Option<Div> {
        let state = self.session.release.borrow();
        let tag = state.latest.clone()?;
        if state.dismissed {
            return None;
        }
        let p = self.palette;
        let url = format!("{}{tag}", updates::RELEASES);
        Some(
            column()
                .w(px(272.))
                .rounded(px(13.))
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.card))
                .shadow_lg()
                .p(px(14.))
                .gap(px(8.))
                .child(
                    row()
                        .justify_between()
                        .child(title(format!("Koeji {tag} available"), 14.).flex_1())
                        .child(
                            p.link("\u{d7}", "", cx, |s, _, _| {
                                s.session.release.borrow_mut().dismissed = true;
                            })
                            .id("dismiss-update")
                            .aria_label("Dismiss update notification")
                            .px(px(6.))
                            .py(px(2.)),
                        ),
                )
                .child(p.small("A new release is available on GitHub."))
                .child(
                    row().pt(px(2.)).child(
                        p.primary("View release \u{2197}", "", cx, move |_, _, cx| {
                            cx.open_url(&url)
                        })
                        .id("open-update")
                        .py(px(7.))
                        .px(px(12.))
                        .text_size(px(13.)),
                    ),
                ),
        )
    }

    pub(super) fn rewrite_fields(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let setup = self.session.setup_pending.get();
        let profile = self.draft.profile.clone();
        let choices = MODES
            .iter()
            .map(|mode| {
                let name = format!("{mode:?}");
                let label = if setup {
                    match mode {
                        Mode::Raw => "Raw · Keep the original transcript",
                        Mode::Clean => "Clean · Fix punctuation and remove false starts",
                        Mode::Structured => "Structured · Organize notes and lists",
                        Mode::Custom => "Custom · Write your own instructions",
                    }
                } else {
                    &name
                };
                Choice::new(name.clone(), label, "pencil")
            })
            .collect();
        let style = self.picker(
            "Rewrite style",
            format!("{:?}", profile.mode),
            choices,
            w,
            cx,
        );
        let mut card = column().gap(px(19.)).child(style);
        if profile.mode == Mode::Raw {
            card.child(p.small(
                "Keep the original transcription and vocabulary replacements. No rewrite model is used.",
            ))
        } else {
            card = card.child(self.provider_fields(w, cx));
            if !profile.rewrite.specialist() && (!setup || profile.mode == Mode::Custom) {
                let prompt = profile.prompt().unwrap_or_default().into();
                let input = self.area("Instructions", prompt, w, cx);
                card = card.child(
                    column()
                        .gap(px(7.))
                        .child(title("Instructions", 14.))
                        .child(input),
                );
            }
            card
        }
    }

    fn models(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let acceleration = self.picker(
            "Hardware acceleration",
            format!("{:?}", self.draft.profile.acceleration),
            PROCESSORS
                .into_iter()
                .map(|(id, label)| Choice::new(format!("{id:?}"), label, "monitor"))
                .collect(),
            w,
            cx,
        );
        let duration = self.picker(
            "Keep models loaded after dictation",
            format!("{:?}", self.draft.profile.keep_warm),
            TIMES
                .into_iter()
                .map(|(id, label)| Choice::new(format!("{id:?}"), label, "clock"))
                .collect(),
            w,
            cx,
        );
        let mut fields = column().gap(px(19.))
            .child(column().gap(px(6.)).child(acceleration).child(p.small("Automatic tries a Vulkan GPU, including integrated graphics, then falls back to CPU. Parakeet always uses the CPU.")))
            .child(column().gap(px(6.)).child(duration).child(p.small("Loaded models use memory between recordings. Closing the window keeps Koeji running in the tray.")))
            .child(title("Downloaded models", 15.));
        if self.config.downloads.is_empty() {
            fields = fields
                .child(p.small("Choose a local model in Transcription or Rewrite to download it."));
        }
        for model in self.config.downloads.iter().copied() {
            let selected = model.selected(&self.config.saved.profile);
            fields = fields.child(
                row()
                    .justify_between()
                    .child(
                        column()
                            .flex_1()
                            .child(title(model.label, 14.))
                            .child(p.small(format!(
                                "{} MB{}",
                                model.bytes.div_ceil(1_000_000),
                                if selected { " · Selected" } else { "" }
                            ))),
                    )
                    .child(
                        p.link("Delete", "trash-2", cx, move |s, w, cx| {
                            s.dialog(Modal::DeleteModel(model), w, cx);
                        })
                        .id(model.key)
                        .aria_label(format!("Delete {}", model.label))
                        .text_color(rgb(p.danger)),
                    ),
            );
        }
        fields
    }

    fn recording(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let mut mics = vec![String::new()];
        for mic in self.config.mics.iter().chain([&self.draft.mic]) {
            if !mics.contains(mic) {
                mics.push(mic.clone());
            }
        }
        let choices = mics
            .iter()
            .map(|m| Choice::new(m, if m.is_empty() { "System default" } else { m }, "mic"))
            .collect();
        let mut fields = column().gap(px(19.)).child(self.picker(
            "Microphone",
            self.draft.mic.clone(),
            choices,
            w,
            cx,
        ));
        if settings::wayland() {
            let (guide, step, example) = GUIDES[self.guide];
            let choices = GUIDES
                .iter()
                .map(|g| Choice::new(g.0, g.0, "keyboard"))
                .collect();
            let selector = self.picker("Wayland shortcut guide", guide.into(), choices, w, cx);
            let instructions = column().gap(px(10.))
                .child(format!("{step} Add this binding or choose your own keys."))
                .child(div().rounded(px(11.)).bg(rgb(p.soft)).p(px(16.)).child(example))
                .child(p.small(
                    "Save and reload your configuration. Keep Koeji running and make sure koeji is on your PATH.",
                ));
            let actions = row()
                .flex_wrap()
                .child(p.button("Copy binding", "", cx, move |s, _, cx| {
                    s.copy(example.into(), cx)
                }))
                .when(self.guide != 4, |d| {
                    d.child(p.button("Copy toggle command", "", cx, |s, _, cx| {
                        s.copy("koeji toggle".into(), cx)
                    }))
                })
                .child(p.button("Open documentation ↗", "", cx, move |s, _, cx| {
                    if let Err(e) = system::open_guide(guide.into()) {
                        s.message(e, cx);
                    }
                }));
            fields = fields.child(selector).child(instructions).child(actions);
        } else {
            fields = fields.child(
                column()
                    .gap(px(7.))
                    .child(
                        row()
                            .justify_between()
                            .child(title("Dictation shortcut", 14.))
                            .child(p.link("Use default", "rotate-ccw", cx, |s, w, cx| {
                                s.dialog(Modal::Shortcut("Ctrl+Alt+K".into()), w, cx)
                            })),
                    )
                    .child(
                        p.button("", "keyboard", cx, |s, w, cx| {
                            s.dialog(Modal::Shortcut(String::new()), w, cx)
                        })
                        .id("record")
                        .justify_start()
                        .child(caps(&self.config.shortcut))
                        .child(div().flex_1())
                        .child("Record shortcut"),
                    )
                    .child(p.small("Saved shortcuts apply immediately.")),
            );
        }
        if let Some(session) = self.diagnostics["session"].as_str() {
            let status = if self.diagnostics["missing"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
            {
                "Missing desktop tools"
            } else {
                "Clipboard and input tools found"
            };
            fields = fields.child(
                row()
                    .justify_between()
                    .child(p.small(format!("{session} · {status}")))
                    .child(p.button("Check again", "", cx, |s, w, cx| s.check_tools(w, cx))),
            );
        }
        fields
    }

    pub(super) fn provider_fields(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let p = self.palette;
        let setup = self.session.setup_pending.get();
        let audio = self.tab == 1;
        let i = self.tab - 1;
        let stage = self.stage().clone();
        let mut fields = column().gap(px(19.));
        if !setup || !audio || stage.provider != Provider::Local {
            let choices = PROVIDERS
                .iter()
                .filter(|(id, _, _)| !setup || !audio || *id != Provider::Local)
                .map(|(id, label, icon)| Choice::new(format!("{id:?}"), *label, icon))
                .collect();
            fields = fields.child(self.picker(
                "Provider",
                format!("{:?}", stage.provider),
                choices,
                w,
                cx,
            ));
        }
        if stage.provider == Provider::Local {
            let installed = self.config.installed.contains(&stage.model);
            let note = if installed {
                "Saving verifies model files."
            } else if stage.model == profile::PARAKEET {
                "Saving downloads Parakeet and its CPU runtime. Existing verified files are reused."
            } else {
                "Koeji downloads the selected model when you save. Internet required for setup."
            };
            let task = if audio { "Transcription" } else { "Rewriting" };
            return fields
                .child(self.picker(
                    "Model",
                    stage.model,
                    local_choices(audio, self.draft.profile.mode),
                    w,
                    cx,
                ))
                .child(
                    row()
                        .items_start()
                        .p(px(16.))
                        .rounded(px(11.))
                        .bg(rgb(p.soft))
                        .text_color(rgb(p.accent))
                        .child(icon(
                            if installed {
                                "shield-check"
                            } else {
                                "hard-drive"
                            },
                            18.,
                        ))
                        .child(
                            column()
                                .flex_1()
                                .gap(px(3.))
                                .child(title(
                                    if installed {
                                        "Local files found"
                                    } else {
                                        "Set up on this device"
                                    },
                                    14.,
                                ))
                                .child(p.small(format!("{note} {task} runs on this device."))),
                        ),
                )
                .when(!setup, |d| {
                    d.child(row().child(p.link(
                        "Manage local models",
                        "settings-2",
                        cx,
                        |s, w, cx| s.navigate(4, 4, w, cx),
                    )))
                });
        }
        let service = provider::service(stage.provider, audio);
        if setup && !audio {
            fields = fields
                .child(p.small("This provider receives the transcript and rewrite instructions."));
        }
        let info = self.config.credentials[service].clone();
        let compatible = stage.provider == Provider::Compatible;
        let saved = !compatible
            || (self.saved_stage().provider == stage.provider
                && self.saved_stage().endpoint == stage.endpoint.trim());
        if compatible {
            let example = if audio {
                "https://…/v1/audio/transcriptions"
            } else {
                "https://…/v1/chat/completions"
            };
            fields = fields.child(
                column()
                    .gap(px(7.))
                    .child(title("Full endpoint", 14.))
                    .child(self.field("Full endpoint", example, stage.endpoint, w, cx)),
            );
        }
        let placeholder = if saved {
            info["env"]
                .as_str()
                .or_else(|| info["saved"].as_str())
                .unwrap_or("Paste API key")
        } else {
            "Enter key for this endpoint"
        };
        let note = if !info["env"].is_null() {
            "Environment key in use. It overrides saved keys."
        } else if saved && !info["saved"].is_null() {
            "Saved on this device. Paste a new key to replace it."
        } else if setup && compatible {
            "Leave blank if your endpoint does not require a key."
        } else {
            "Keys are stored in your OS credential store when you save."
        };
        let heading = row().justify_between().child(title("API key", 14.)).when(
            !setup && !info["saved"].is_null(),
            |d| {
                d.child(
                    p.link("Remove saved key", "trash-2", cx, move |s, w, cx| {
                        s.dialog(Modal::RemoveKey(service.into()), w, cx)
                    })
                    .text_color(rgb(p.danger)),
                )
            },
        );
        if self.shares_transcription_key() {
            fields = fields.child(p.small(format!("Using your {service} transcription key.")));
        } else {
            fields = fields.child(
                column()
                    .gap(px(7.))
                    .child(heading)
                    .child(self.field("API key", placeholder, self.keys[i].clone(), w, cx))
                    .child(p.small(note)),
            );
        }
        let mut models = Vec::new();
        if !stage.model.is_empty() {
            models.push(Choice::new(&stage.model, &stage.model, "layers"));
        }
        models.extend(
            self.catalog
                .iter()
                .filter(|id| **id != stage.model)
                .map(|id| Choice::new(id, id, "layers")),
        );
        models.push(Choice::new("", "Enter a custom model ID", "pencil"));
        let mut model_box = self
            .picker(
                "Model",
                if self.manual[i] {
                    String::new()
                } else {
                    stage.model.clone()
                },
                models,
                w,
                cx,
            )
            .relative()
            .child(
                p.link("Refresh", "refresh-cw", cx, |s, w, cx| s.fetch(true, w, cx))
                    .id("refresh-models")
                    .absolute()
                    .top(px(-5.))
                    .right_0(),
            );
        if self.manual[i] {
            model_box = model_box.child(self.field(
                "Custom model ID",
                "Enter model ID",
                stage.model,
                w,
                cx,
            ));
        }
        fields.child(model_box.child(p.small(if self.lookup_note.is_empty() {
            "Refresh to load models, or enter your own model ID.".into()
        } else {
            self.lookup_note.clone()
        })))
    }

    pub(super) fn missing_models(&self) -> usize {
        let profile = &self.draft.profile;
        [&profile.audio, &profile.rewrite]
            .into_iter()
            .take(if profile.mode == Mode::Raw { 1 } else { 2 })
            .filter(|s| s.provider == Provider::Local && !self.config.installed.contains(&s.model))
            .count()
    }

    pub(super) fn save_bar(&self, pad: f32, cx: &Cx) -> Div {
        let p = self.palette;
        let missing = self.missing_models();
        let mut bar = column()
            .w_full()
            .border_t_1()
            .border_color(rgb(p.line))
            .py(px(16.))
            .gap(px(8.));
        if !self.error.is_empty() {
            bar = bar.child(p.alert(self.error.clone()));
        }
        let content = if self.progress.is_empty() {
            let (label, symbol) = if !self.error.is_empty() {
                ("Retry", "refresh-cw")
            } else if missing > 0 {
                ("Set up & save", "download")
            } else {
                ("Save changes", "check")
            };
            let hint = match missing {
                0 => String::new(),
                1 => "1 local model to install".into(),
                _ => format!("{missing} local models to install"),
            };
            row()
                .justify_between()
                .child(p.small(hint).flex_1())
                .child(p.link("Discard changes", "", cx, |s, w, cx| s.reset(w, cx)))
                .child(p.primary(label, symbol, cx, |s, w, cx| {
                    if s.draft.days < s.config.saved.days {
                        s.dialog(Modal::Retention, w, cx);
                    } else {
                        s.save(w, cx);
                    }
                }))
        } else {
            row()
                .min_h(px(41.))
                .child(gpui_component::spinner::Spinner::new())
                .child(self.progress.clone())
        };
        column()
            .w_full()
            .max_w(px(CONTENT_WIDTH))
            .self_center()
            .px(px(pad))
            .child(bar.child(content))
    }

    pub(super) fn save(&mut self, w: &mut Window, cx: &mut Cx) {
        if !self.progress.is_empty() {
            return;
        }
        let sim = self.sim;
        let keys = self.keys.to_vec();
        let settings::Draft {
            mut profile,
            mic,
            days,
        } = self.draft.clone();
        for stage in [&mut profile.audio, &mut profile.rewrite] {
            stage.model = stage.model.trim().into();
            stage.endpoint = stage.endpoint.trim().into();
        }
        if self.session.setup_pending.get()
            && let Err(error) = settings::validate_setup(&profile, &keys, &self.config.credentials)
        {
            self.error = error;
            return;
        }
        self.error.clear();
        self.progress = "Saving settings…".into();
        let (tx, rx) = async_channel::unbounded();
        cx.spawn(async move |view, cx| {
            while let Ok(message) = rx.recv().await {
                if view
                    .update(cx, |s, cx| {
                        if !s.progress.is_empty() {
                            s.progress = message;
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
        Self::work(
            w,
            cx,
            move || {
                block_on(settings::save(sim, profile, keys, mic, days, |message| {
                    let _ = tx.try_send(message);
                }))
                .map(|saved| {
                    (
                        saved,
                        provider::credentials(),
                        crate::installer::installed(),
                        crate::installer::downloads(),
                    )
                })
            },
            move |s, result, w, cx| {
                s.progress.clear();
                if sim != s.sim {
                    return;
                }
                match result {
                    Ok((saved, credentials, installed, downloads)) => {
                        s.keys = Default::default();
                        s.fields.remove("API key");
                        s.config.saved = saved.clone();
                        s.draft = saved;
                        s.config.credentials = credentials;
                        s.config.installed = installed;
                        s.config.downloads = downloads;
                        if s.session.setup_pending.replace(false) {
                            s.navigate(0, 0, w, cx);
                            s.message("Setup complete", cx);
                        } else {
                            s.message("Settings saved", cx);
                        }
                    }
                    Err(e) => {
                        s.error = e;
                        if !s.session.setup_pending.get() {
                            s.message(
                                "Could not save settings. Your selections are still available.",
                                cx,
                            );
                        }
                    }
                }
            },
        );
    }
}

#[core::prelude::v1::test]
fn only_qwen_supports_local_structured_and_custom() {
    for mode in [Mode::Structured, Mode::Custom] {
        assert_eq!(local_choices(false, mode).len(), 1);
        assert!(
            local_choices(false, mode)[0]
                == Choice::new(profile::QWEN, "Qwen 3.5 · 0.8B", "layers").size(533)
        );
    }
    assert_eq!(local_choices(false, Mode::Clean).len(), 3);
    assert_eq!(local_choices(true, Mode::Raw).len(), 2);
}
