use super::*;

pub(super) fn modifiers(m: Modifiers) -> Vec<&'static str> {
    let mut parts = vec![];
    if m.control {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    if m.platform {
        parts.push("Super");
    }
    parts
}
fn chord(key: &Keystroke) -> Result<String, String> {
    let mut parts = modifiers(key.modifiers);
    let code = match key.key.as_str() {
        "space" => "Space".into(),
        "enter" => "Enter".into(),
        "up" => "ArrowUp".into(),
        "down" => "ArrowDown".into(),
        "left" => "ArrowLeft".into(),
        "right" => "ArrowRight".into(),
        k if (k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric())
            || k.strip_prefix('f')
                .and_then(|f| f.parse::<u8>().ok())
                .is_some_and(|f| (1..=24).contains(&f)) =>
        {
            k.to_ascii_uppercase()
        }
        _ => return Err("Use a letter, digit, function key, arrow, Enter or Space.".into()),
    };
    parts.push(&code);
    let label = parts.join("+");
    shortcuts::parse(&label)?;
    Ok(label)
}

impl Dashboard {
    pub(super) fn dialog(&mut self, modal: Modal, w: &mut Window, cx: &mut Cx) {
        if self.saving_rule || !self.progress.is_empty() {
            return;
        }
        self.session
            .capturing
            .store(matches!(modal, Modal::Shortcut(_)), Ordering::Release);
        self.held.clear();
        self.modal = Some(modal);
        self.modal_error.clear();
        self.fields.remove("When I say");
        self.areas.remove("Replace with");
        w.focus(&self.focus, cx);
    }

    pub(super) fn dismiss(&mut self, w: &mut Window, cx: &mut Cx) {
        self.modal = None;
        self.session.capturing.store(false, Ordering::Release);
        w.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn key_down(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        if self.modal.is_none() {
            return;
        }
        if e.keystroke.key == "escape" {
            self.dismiss(w, cx);
            return;
        }
        if let Some(Modal::Shortcut(candidate)) = &mut self.modal {
            if e.keystroke.key == "tab" {
                return;
            }
            w.prevent_default();
            cx.stop_propagation();
            self.modal_error.clear();
            match chord(&e.keystroke) {
                Ok(value) => *candidate = value,
                Err(e) => {
                    candidate.clear();
                    self.modal_error = e;
                }
            }
            cx.notify();
        }
    }

    fn confirm(&mut self, w: &mut Window, cx: &mut Cx) {
        let Some(modal) = self.modal.clone() else {
            return;
        };
        match modal {
            Modal::Retention => {
                self.dismiss(w, cx);
                self.save(w, cx);
            }
            Modal::DeleteHistory(id) => {
                self.dismiss(w, cx);
                self.refresh(Some(id), w, cx);
            }
            Modal::DeleteModel(model) => {
                self.dismiss(w, cx);
                self.progress = "Deleting model…".into();
                Self::work(
                    w,
                    cx,
                    move || {
                        let result = crate::installer::delete(model);
                        (
                            result,
                            crate::installer::installed(),
                            crate::installer::downloads(),
                        )
                    },
                    move |s, (result, installed, downloads), _, cx| {
                        s.progress.clear();
                        s.config.installed = installed;
                        s.config.downloads = downloads;
                        match result {
                            Ok(()) => s.message(format!("{} deleted", model.label), cx),
                            Err(e) => s.message(e, cx),
                        }
                    },
                );
            }
            Modal::RemoveKey(name) => {
                self.dismiss(w, cx);
                for (i, stage) in [&self.draft.profile.audio, &self.draft.profile.rewrite]
                    .iter()
                    .enumerate()
                {
                    if stage.provider != Provider::Local
                        && provider::service(stage.provider, i == 0) == name
                    {
                        self.keys[i].clear();
                    }
                }
                self.lookup_id += 1;
                self.fields.remove("API key");
                Self::work(
                    w,
                    cx,
                    move || provider::remove(&name).map(|_| provider::credentials()),
                    |s, result, w, cx| match result {
                        Ok(info) => {
                            s.config.credentials = info;
                            s.lookup(false, w, cx);
                            s.message("Saved key removed", cx);
                        }
                        Err(e) => s.message(e, cx),
                    },
                );
            }
            Modal::Shortcut(value) => {
                let result = self.session.binding.borrow_mut().save(self.sim, &value);
                match result {
                    Ok(()) => {
                        self.config.shortcut = value;
                        self.dismiss(w, cx);
                        self.message("Shortcut saved", cx);
                    }
                    Err(e) => self.modal_error = e,
                }
            }
            Modal::DeleteRule(_) | Modal::Rule(..) => {
                if self.saving_rule {
                    return;
                }
                let mut rules = self.config.rules.clone();
                if let Modal::DeleteRule(i) = modal {
                    rules.remove(i);
                } else if let Modal::Rule(kind, index) = modal {
                    let trigger = self.fields["When I say"].read(cx).value().trim().to_owned();
                    let replacement = self.areas["Replace with"].read(cx).value().to_string();
                    let rule = Rule {
                        kind,
                        trigger,
                        replacement,
                    };
                    if let Some(i) = index {
                        rules[i] = rule;
                    } else {
                        rules.insert(0, rule);
                    }
                }
                self.saving_rule = true;
                let sim = self.sim;
                Self::work(
                    w,
                    cx,
                    move || settings::save_rules(sim, rules),
                    move |s, result, w, cx| {
                        s.saving_rule = false;
                        if sim != s.sim {
                            return;
                        }
                        match result {
                            Ok(rules) => {
                                s.config.rules = rules;
                                s.sync_rules();
                                s.update_preview(cx);
                                s.dismiss(w, cx);
                                s.message("Vocabulary saved", cx);
                            }
                            Err(e) => s.modal_error = e,
                        }
                    },
                );
            }
        }
    }

    pub(super) fn render_dialog(
        &mut self,
        modal: Modal,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Stateful<Div> {
        let p = self.palette;
        let mut body = column().gap(px(12.));
        let mut confirm = "Confirm";
        let heading = match modal {
            Modal::Shortcut(candidate) => {
                confirm = "Save shortcut";
                body = body
                    .child(p.small("Hold Ctrl, Alt, Shift or Super, then press another key."))
                    .child(
                        row()
                            .min_h(px(112.))
                            .bg(rgb(p.bg))
                            .justify_center()
                            .rounded(px(14.))
                            .border_1()
                            .border_color(rgb(0x829689))
                            .when(candidate.is_empty() && !self.held.is_empty(), |d| {
                                d.child(caps(&self.held)).child("+")
                            })
                            .when(candidate.is_empty() && self.held.is_empty(), |d| {
                                d.child(icon("keyboard", 30.))
                                    .child("Press a key combination")
                            })
                            .when(!candidate.is_empty(), |d| d.child(caps(&candidate))),
                    )
                    .child(
                        row()
                            .justify_between()
                            .child(p.small("Current shortcut"))
                            .child(caps(&self.config.shortcut)),
                    );
                "Record shortcut".to_owned()
            }
            Modal::Rule(kind, index) => {
                confirm = "Save";
                let rule = index
                    .map(|i| self.config.rules[i].clone())
                    .unwrap_or_default();
                let snippet = kind == Kind::Snippet;
                body = body
                    .child(p.small(if snippet {
                        "Insert this exact text, even with rewriting on."
                    } else {
                        "Correct a name or spelling before rewriting."
                    }))
                    .child(title("When I say", 14.))
                    .child(self.field(
                        "When I say",
                        if snippet { "my signature" } else { "co jee" },
                        rule.trigger,
                        w,
                        cx,
                    ))
                    .child(title("Replace with", 14.))
                    .child(self.area("Replace with", rule.replacement, w, cx));
                format!(
                    "{} {}",
                    if index.is_some() { "Edit" } else { "New" },
                    if snippet {
                        "snippet"
                    } else {
                        "dictionary word"
                    }
                )
            }
            Modal::DeleteRule(i) => format!(
                "Remove this {}?",
                if self.config.rules[i].kind == Kind::Snippet {
                    "snippet"
                } else {
                    "dictionary word"
                }
            ),
            Modal::DeleteModel(model) => {
                confirm = "Delete model";
                body = body.child(p.small(format!("This removes {} MB of model files from this device. Your transcripts and other downloads will stay.", model.bytes.div_ceil(1_000_000))));
                if model.selected(&self.config.saved.profile) {
                    body = body.child(p.alert("This model is selected. Choose another model or download it again before using it."));
                }
                format!("Delete {}?", model.label)
            }
            Modal::DeleteHistory(0) => "Permanently delete all transcripts?".into(),
            Modal::DeleteHistory(_) => "Delete this transcript?".into(),
            Modal::RemoveKey(name) => {
                body = body.child(p.small("This affects every stage that uses it."));
                format!("Remove the saved {name} key from this device?")
            }
            Modal::Retention => format!("Delete transcripts older than {} days?", self.draft.days),
        };
        if !self.modal_error.is_empty() {
            body = body.child(p.alert(self.modal_error.clone()));
        }
        let dialog = p
            .card()
            .w(px(440.))
            .p(px(26.))
            .gap(px(16.))
            .rounded(px(18.))
            .shadow_lg()
            .child(title(heading, 22.))
            .child(body)
            .child(
                row()
                    .justify_end()
                    .border_t_1()
                    .border_color(rgb(p.line))
                    .pt(px(18.))
                    .child(p.button("Cancel", "", cx, |s, w, cx| s.dismiss(w, cx)))
                    .child(p.primary(confirm, "check", cx, |s, w, cx| s.confirm(w, cx))),
            );
        div()
            .id("overlay")
            .absolute()
            .inset_0()
            .bg(rgba(0x10101070))
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .child(dialog.with_animation(
                "dialog",
                Animation::new(Duration::from_millis(200)),
                |d, t| d.opacity(t).relative().top(px(5. * (1. - t))),
            ))
    }
}

#[core::prelude::v1::test]
fn captured_chords_are_validated() {
    let key = Keystroke::parse("ctrl-alt-k").unwrap();
    assert_eq!(chord(&key).unwrap(), "Ctrl+Alt+K");
    assert!(chord(&Keystroke::parse("ctrl-v").unwrap()).is_err());
}
