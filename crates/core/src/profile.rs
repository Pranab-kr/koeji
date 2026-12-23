use crate::history::History;
use serde::{Deserialize, Serialize};
pub const PARAKEET: &str = "parakeet-tdt-0.6b-v3";
pub const KEY: &str = "profile";
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Provider {
    Groq,
    OpenAI,
    Gemini,
    Compatible,
    Local,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    pub provider: Provider,
    pub model: String,
    pub endpoint: String,
}
impl Stage {
    pub fn new(provider: Provider, audio: bool) -> Self {
        use Provider::*;
        let model = match (provider, audio) {
            (Groq, true) => "whisper-large-v3-turbo",
            (Groq, false) => "openai/gpt-oss-20b",
            (OpenAI, true) => "gpt-4o-mini-transcribe",
            (OpenAI, false) => "gpt-4o-mini",
            (Gemini, _) => "gemini-3.5-flash-lite",
            (Compatible, _) => "",
            (Local, true) => "ggml-base.bin",
            (Local, false) => "qwen2.5-0.5b-instruct-q4_k_m.gguf",
        };
        Self {
            provider,
            model: model.into(),
            endpoint: String::new(),
        }
    }
    pub fn valid_local(&self, audio: bool) -> bool {
        self.provider == Provider::Local
            && self.endpoint.is_empty()
            && (self.model == Self::new(Provider::Local, audio).model
                || (audio && self.model == PARAKEET))
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.model.trim().is_empty() || self.model.contains(char::is_whitespace) {
            return Err("Enter a model ID without spaces".into());
        }
        if self.provider == Provider::Gemini
            && !self
                .model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        {
            return Err("Use a bare Gemini model ID".into());
        }
        if self.provider == Provider::Compatible {
            let url =
                url::Url::parse(&self.endpoint).map_err(|_| "Enter a complete endpoint URL")?;
            let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
            if !(url.scheme() == "https" || local && url.scheme() == "http")
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
            {
                return Err(
                    "Use HTTPS or loopback HTTP without credentials, query or fragment".into(),
                );
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    Raw,
    Clean,
    Structured,
    Custom,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub audio: Stage,
    pub rewrite: Stage,
    pub mode: Mode,
    pub clean: String,
    pub structured: String,
    pub custom: String,
}
impl Default for Profile {
    fn default() -> Self {
        Self{
        audio:Stage::new(Provider::Groq,true),rewrite:Stage::new(Provider::Groq,false),mode:Mode::Raw,
        clean:"Remove filler words and false starts, resolve explicit self-corrections and correct punctuation.".into(),
        structured:"Organize spoken steps as a numbered list or notes into short sections. Never invent tasks, names or deadlines.".into(),
        custom:"Format the dictation as a concise email.".into()
    }
    }
}
impl Profile {
    pub fn prompt(&self) -> Option<&str> {
        match self.mode {
            Mode::Raw => None,
            Mode::Clean => Some(&self.clean),
            Mode::Structured => Some(&self.structured),
            Mode::Custom => Some(&self.custom),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        for (stage, audio) in [(&self.audio, true), (&self.rewrite, false)] {
            if (audio || self.mode != Mode::Raw)
                && stage.provider == Provider::Local
                && !stage.valid_local(audio)
            {
                return Err("Invalid local model".into());
            }
        }
        self.audio.validate()?;
        if let Some(prompt) = self.prompt() {
            self.rewrite.validate()?;
            if prompt.trim().is_empty() {
                return Err("Enter a rewrite prompt".into());
            }
        }
        Ok(())
    }
    pub fn load(db: &History) -> Result<Self, String> {
        let get = |key| db.get(key).map_err(|e| e.to_string());
        if let Some(json) = get(KEY)? {
            return serde_json::from_str(&json).map_err(|e| e.to_string());
        }
        let mut profile = Self::default();
        if let Some(model) = get("model")? {
            profile.audio.model = model
        }
        if let Some(model) = get("clean_model")? {
            profile.rewrite.model = model
        }
        if get("clean")?.as_deref() == Some("1") {
            profile.mode = Mode::Clean
        }
        Ok(profile)
    }
}

#[test]
fn validation_is_per_active_stage() {
    let mut p = Profile {
        rewrite: Stage::new(Provider::Compatible, false),
        ..Default::default()
    };
    assert_eq!(p.prompt(), None);
    assert!(p.validate().is_ok());
    p.mode = Mode::Structured;
    assert_eq!(p.prompt(), Some(p.structured.as_str()));
    assert!(p.validate().is_err());
    p.rewrite.model = "custom".into();
    for url in [
        "http://remote.example/chat",
        "https://u:p@host/chat",
        "https://host/chat?key=secret",
    ] {
        p.rewrite.endpoint = url.into();
        assert!(p.validate().is_err())
    }
    p.rewrite.endpoint = "http://127.0.0.1:9010/v1/chat/completions".into();
    assert!(p.validate().is_ok());
    p.mode = Mode::Custom;
    p.custom.clear();
    assert!(p.validate().is_err());
}
