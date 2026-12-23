use super::*;
use koeji_core::{
    profile::{self, Mode, Profile, Provider, Stage},
    rules::{self, Kind, Rule, Rules},
};

#[derive(Default)]
pub(super) struct Editor {
    profile: Profile,
    rows: Vec<Rule>,
    draft: Rule,
    index: Option<usize>,
    sample: String,
    active: &'static str,
    error: Option<String>,
}
impl Editor {
    fn field(&mut self) -> &mut String {
        let p = &mut self.profile;
        match self.active {
            "Speech model" => &mut p.audio.model,
            "Text model" => &mut p.rewrite.model,
            "Audio URL" => &mut p.audio.endpoint,
            "Chat URL" => &mut p.rewrite.endpoint,
            "Prompt" => match p.mode {
                Mode::Structured => &mut p.structured,
                Mode::Custom => &mut p.custom,
                _ => &mut p.clean,
            },
            "Trigger" => &mut self.draft.trigger,
            "Replacement" => &mut self.draft.replacement,
            _ => &mut self.sample,
        }
    }
    pub(super) fn input(&mut self, key: &Keystroke, cx: &mut Context<Dashboard>) -> bool {
        if self.active.is_empty() {
            return false;
        }
        match key.key.as_str() {
            "escape" => self.active = "",
            "backspace" => {
                self.field().pop();
            }
            "enter" if matches!(self.active, "Prompt" | "Replacement" | "Test phrase") => {
                self.field().push('\n')
            }
            "enter" => self.active = "",
            "v" if key.modifiers.control => {
                if let Some(s) = cx.read_from_clipboard().and_then(|v| v.text()) {
                    self.field().push_str(&s)
                }
            }
            _ if key.modifiers.control || key.modifiers.alt => (),
            "space" => self.field().push(' '),
            _ => {
                if let Some(c) = &key.key_char {
                    self.field().push_str(c)
                } else if key.key.chars().count() == 1 {
                    self.field().push_str(&key.key)
                }
            }
        }
        true
    }
    fn candidate(&self) -> Result<(Vec<Rule>, Rules), String> {
        let mut rows = self.rows.clone();
        if let Some(i) = self.index {
            rows[i] = self.draft.clone()
        } else if !self.draft.trigger.is_empty() || !self.draft.replacement.is_empty() {
            rows.push(self.draft.clone())
        }
        let rules = Rules::parse(&serde_json::to_string(&rows).map_err(|e| e.to_string())?)?;
        Ok((rows, rules))
    }
    fn reset(&mut self) {
        self.index = None;
        self.draft = Rule::default();
        self.active = ""
    }
}

impl Dashboard {
    pub(super) fn load_editor(&mut self) {
        self.editor = Editor::default();
        let Some(db) = &self.db else {
            self.editor.error = Some("Settings unavailable".into());
            return;
        };
        let load = || -> Result<Editor, String> {
            let profile = Profile::load(db)?;
            let data = db
                .get(rules::KEY)
                .map_err(|e| e.to_string())?
                .unwrap_or_else(|| "[]".into());
            let rows = serde_json::from_str(&data).map_err(|e| e.to_string())?;
            Ok(Editor {
                profile,
                rows,
                ..Default::default()
            })
        };
        match load() {
            Ok(editor) => self.editor = editor,
            Err(e) => self.editor.error = Some(e),
        }
    }
    fn input_box(&self, cx: &mut Context<Self>, name: &'static str, value: &str) -> Div {
        let active = self.editor.active == name;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                line()
                    .justify_between()
                    .child(hint(name))
                    .child(
                        self.action(cx, (name, 0usize), "Clear", MUTED, move |d, _| {
                            d.editor.active = name;
                            d.editor.field().clear()
                        }),
                    ),
            )
            .child(
                div()
                    .id(name)
                    .bg(rgb(0x141821))
                    .border_1()
                    .border_color(rgb(if active { MINT } else { 0x394252 }))
                    .rounded_md()
                    .p_2()
                    .text_sm()
                    .cursor_text()
                    .child(format!(
                        "{value}{}",
                        if active {
                            "▏"
                        } else if value.is_empty() {
                            "Click to type or paste"
                        } else {
                            ""
                        }
                    ))
                    .on_click(cx.listener(move |d, _, _, cx| {
                        d.editor.active = name;
                        cx.notify()
                    })),
            )
    }
    fn stage(&self, cx: &mut Context<Self>, audio: bool) -> Div {
        let p = &self.editor.profile;
        let stage = if audio { &p.audio } else { &p.rewrite };
        let mut providers = line().child(hint(if audio { "Audio" } else { "Text" }));
        for (i, choice) in [
            Provider::Groq,
            Provider::OpenAI,
            Provider::Gemini,
            Provider::Compatible,
            Provider::Local,
        ]
        .into_iter()
        .enumerate()
        {
            providers = providers.child(self.action(
                cx,
                ("provider", i + 5 * usize::from(audio)),
                format!("{choice:?}"),
                if stage.provider == choice {
                    MINT
                } else {
                    MUTED
                },
                move |d, _| {
                    let p = &mut d.editor.profile;
                    let stage = if audio { &mut p.audio } else { &mut p.rewrite };
                    if stage.provider != choice {
                        *stage = Stage::new(choice, audio)
                    }
                    d.editor.active = "";
                },
            ))
        }
        div().flex().flex_col().gap_2().child(providers)
        .child(hint(match stage.provider{
            Provider::Local if audio && stage.model==profile::PARAKEET=>"On device · Parakeet TDT v3 · 672 MB · setup-local.py parakeet",
            Provider::Local if audio=>"On device · Whisper Base · 148 MB · setup-local.py whisper",
            Provider::Local if stage.specialist()=>"English cleanup only. Uses the model's fixed instructions.",
            Provider::Local=>"Qwen 3.5 0.8B supports editable prompts and all rewrite modes.",
            Provider::Compatible=>"Sends data to the configured server.",
            _ if audio=>"Cloud · sends recorded audio.",
            _=>"Cloud · sends text for rewriting.",
        }))
        .when(audio && stage.provider==Provider::Local,|c|{
            let parakeet=stage.model==profile::PARAKEET;
            c.child(line().child(self.action(cx,"whisper","Whisper Base",if parakeet{MUTED}else{MINT},|d,_|d.editor.profile.audio=Stage::new(Provider::Local,true)))
                .child(self.action(cx,"parakeet","Parakeet TDT v3",if parakeet{MINT}else{MUTED},|d,_|d.editor.profile.audio.model=profile::PARAKEET.into())))
        })
        .when(!audio && stage.provider==Provider::Local && p.mode==Mode::Clean,|c|{
            let mut row=line();
            for (key,label,file) in profile::REWRITERS{
                row=row.child(self.action(cx,key,label,if stage.model==file{MINT}else{MUTED},move|d,_|{
                    d.editor.profile.rewrite.model=file.into();
                    d.editor.active="";
                }));
            }
            let key=profile::REWRITERS.iter().find(|(_,_,file)|*file==stage.model).map(|v|v.0).unwrap_or("rewrite");
            c.child(row).child(hint(format!("Install with scripts/setup-local.py {key}")))
        })
        .when(stage.provider!=Provider::Local, |c|c.child(self.input_box(cx,if audio{"Speech model"}else{"Text model"},&stage.model)))
        .when(stage.provider==Provider::Compatible,|c|c.child(hint("Use the full OpenAI-compatible URL for this stage. Only use a server you trust.")).child(self.input_box(cx,if audio{"Audio URL"}else{"Chat URL"},&stage.endpoint)))
    }
    pub(super) fn providers(&self, cx: &mut Context<Self>) -> Div {
        if let Some(error) = &self.editor.error {
            return card().child(error.clone());
        }
        let p = &self.editor.profile;
        let mut modes = line().child(hint("Rewrite"));
        for (i, mode) in [Mode::Raw, Mode::Clean, Mode::Structured, Mode::Custom]
            .into_iter()
            .enumerate()
        {
            modes = modes.child(self.action(
                cx,
                ("mode", i),
                format!("{mode:?}"),
                if p.mode == mode { MINT } else { MUTED },
                move |d, _| {
                    if matches!(mode, Mode::Structured | Mode::Custom)
                        && d.editor.profile.rewrite.specialist()
                    {
                        d.editor.profile.rewrite.model = profile::QWEN.into();
                    }
                    d.editor.profile.mode = mode;
                    d.editor.active = ""
                },
            ))
        }
        card().child("Transcription and rewrite").child(hint("Set credentials with koeji-daemon --set-key NAME. Use Audio or Rewrite for compatible endpoints."))
        .child(self.stage(cx,true)).child(modes)
        .when_some(p.prompt(),|c,prompt|c.child(self.stage(cx,false)).when(!p.rewrite.specialist(),|c|c.child(self.input_box(cx,"Prompt",prompt))))
        .child(line().child(self.action(cx,"save-profile","Save profile",MINT,|d,_|{
            let p=&d.editor.profile;
            d.note=match p.validate(){
                Err(e)=>e,
                Ok(())=>if d.db.as_ref().is_some_and(|db|db.set(profile::KEY,&serde_json::to_string(p).unwrap()).is_ok()){"Saved for the next recording".into()}else{"Could not save profile".into()}
            };
            d.editor.active="";
        })))
    }
    fn store_rows(&mut self, rows: Vec<Rule>) {
        let Some(db) = &self.db else { return };
        let current = db
            .get(rules::KEY)
            .ok()
            .map(|value| value.unwrap_or_else(|| "[]".into()))
            .and_then(|value| serde_json::from_str::<Vec<Rule>>(&value).ok());
        if current.as_ref() != Some(&self.editor.rows) {
            self.note = "Rules changed elsewhere. Reopen Settings before editing.".into();
            return;
        }
        let json = serde_json::to_string(&rows).unwrap();
        if db.set(rules::KEY, &json).is_ok() {
            self.editor.rows = rows;
            self.editor.reset();
            self.note = "Rules saved".into()
        } else {
            self.note = "Could not save rules".into()
        }
    }
    pub(super) fn phrases(&self, cx: &mut Context<Self>) -> Div {
        let e = &self.editor;
        if e.error.is_some() {
            return div();
        }
        let preview = match e.candidate() {
            Ok((_, rules)) => {
                rules
                    .expand(if e.sample.is_empty() {
                        &e.draft.trigger
                    } else {
                        &e.sample
                    })
                    .text
            }
            Err(error) => error,
        };
        let mut c=card().child("Snippets and dictionary")
        .child(hint("Snippets stay literal. Dictionary corrections can be rewritten. Enter adds a line to the replacement."))
        .child(line().child(self.action(cx,"snippet","Snippet",if e.draft.kind==Kind::Snippet{MINT}else{MUTED},|d,_|d.editor.draft.kind=Kind::Snippet))
            .child(self.action(cx,"dictionary","Dictionary",if e.draft.kind==Kind::Dictionary{MINT}else{MUTED},|d,_|d.editor.draft.kind=Kind::Dictionary)))
        .child(self.input_box(cx,"Trigger",&e.draft.trigger))
        .child(self.input_box(cx,"Replacement",&e.draft.replacement))
        .child(self.input_box(cx,"Test phrase",&e.sample))
        .child(hint("Local preview")).child(div().text_color(rgb(MINT)).child(preview))
        .child(line().child(self.action(cx,"save-rule",if e.index.is_some(){"Update rule"}else{"Add rule"},MINT,|d,_|{
            if d.editor.draft.trigger.trim().is_empty(){d.note="Enter a trigger".into();return}
            match d.editor.candidate(){Ok((rows,_))=>d.store_rows(rows),Err(error)=>d.note=error}
        })).child(self.action(cx,"reset-rule","New rule",MUTED,|d,_|d.editor.reset())));
        for (i, row) in e.rows.iter().enumerate() {
            c = c.child(
                line()
                    .child(
                        div()
                            .flex_1()
                            .child(hint(format!("{:?}", row.kind)))
                            .child(row.trigger.clone()),
                    )
                    .child(
                        self.action(cx, ("edit-rule", i), "Edit", MINT, move |d, _| {
                            d.editor.index = Some(i);
                            d.editor.draft = d.editor.rows[i].clone();
                            d.editor.active = "Trigger";
                        }),
                    )
                    .child(
                        self.action(cx, ("delete-rule", i), "Delete", RED, move |d, _| {
                            let mut rows = d.editor.rows.clone();
                            rows.remove(i);
                            d.store_rows(rows)
                        }),
                    ),
            )
        }
        c
    }
}

#[::core::prelude::v1::test]
fn preview_tracks_unsaved_edits_and_duplicates() {
    let mut editor = Editor::default();
    editor.draft.trigger = "sign off".into();
    editor.draft.replacement = "Best,\nSam".into();
    let (rows, preview) = editor.candidate().unwrap();
    assert_eq!(preview.expand("Sign off!").text, "Best,\nSam!");
    editor.rows = rows;
    editor.draft.kind = Kind::Dictionary;
    assert!(editor.candidate().is_err());
    editor.index = Some(0);
    editor.draft.replacement = "Regards".into();
    let (updated, preview) = editor.candidate().unwrap();
    assert_eq!(updated.len(), 1);
    assert_eq!(preview.expand("sign off").masked, "Regards");
    editor.reset();
    assert_eq!(editor.rows[0].replacement, "Best,\nSam");
}
