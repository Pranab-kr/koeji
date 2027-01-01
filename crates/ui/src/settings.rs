use cpal::traits::{DeviceTrait, HostTrait};
use koeji_core::{
    history::{Day, Entry, History, now, today},
    profile::{self, Profile, Provider, Stage},
    rules::{self, Rule, Rules},
};
use koeji_daemon::provider;
use serde_json::Value;
#[cfg(test)]
use serde_json::json;

fn err(e: impl ToString) -> String {
    e.to_string()
}
pub use koeji_daemon::helpers::wayland;
pub fn shortcut(db: &History) -> String {
    db.get("shortcut")
        .ok()
        .flatten()
        .unwrap_or_else(|| "Ctrl+Alt+K".into())
}

#[derive(Clone)]
pub struct Draft {
    pub profile: Profile,
    pub mic: String,
    pub days: i64,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            profile: Profile::default(),
            mic: String::new(),
            days: 30,
        }
    }
}
#[derive(Default)]
pub struct Config {
    pub check_updates: bool,
    pub needs_setup: bool,
    pub saved: Draft,
    pub credentials: Value,
    pub mics: Vec<String>,
    pub shortcut: String,
    pub installed: Vec<String>,
    pub downloads: Vec<crate::installer::ModelFiles>,
    pub rules: Vec<Rule>,
    pub theme: Option<String>,
}

pub fn save_rules(sim: bool, rules: Vec<Rule>) -> Result<Vec<Rule>, String> {
    let json = serde_json::to_string(&rules).map_err(err)?;
    Rules::parse(&json)?;
    History::open(sim)
        .map_err(err)?
        .set(rules::KEY, &json)
        .map_err(err)?;
    Ok(rules)
}

pub fn load(sim: bool) -> Result<Config, String> {
    let db = History::open(sim).map_err(err)?;
    let mics = cpal::default_host()
        .input_devices()
        .into_iter()
        .flatten()
        .filter_map(|d| d.name().ok())
        .collect();
    let rules = db
        .get(rules::KEY)
        .map_err(err)?
        .unwrap_or_else(|| "[]".into());
    Ok(Config {
        check_updates: crate::updates::enabled(&db)?,
        needs_setup: !sim && db.needs_setup().map_err(err)?,
        saved: Draft {
            profile: Profile::load(&db)?,
            mic: db.get("mic").map_err(err)?.unwrap_or_default(),
            days: db.days().map_err(err)?,
        },
        credentials: provider::credentials(),
        shortcut: shortcut(&db),
        mics,
        installed: crate::installer::installed(),
        downloads: crate::installer::downloads(),
        rules: serde_json::from_str(&rules).map_err(err)?,
        theme: db.get("theme").map_err(err)?,
    })
}

fn validate_key(
    provider: Provider,
    audio: bool,
    key: &str,
    credentials: &Value,
) -> Result<(), String> {
    if matches!(provider, Provider::Local | Provider::Compatible) || !key.trim().is_empty() {
        return Ok(());
    }
    let service = provider::service(provider, audio);
    let info = &credentials[service];
    if ["env", "saved"]
        .iter()
        .any(|&source| info[source].as_str().is_some_and(|mask| !mask.is_empty()))
    {
        return Ok(());
    }
    Err(format!("Enter your {service} API key to continue."))
}

pub fn validate_transcription(stage: &Stage, key: &str, credentials: &Value) -> Result<(), String> {
    if stage.provider == Provider::Local && !stage.valid_local(true) {
        return Err("Invalid local model".into());
    }
    stage.validate()?;
    validate_key(stage.provider, true, key, credentials)
}

pub fn validate_setup(
    profile: &Profile,
    keys: &[String],
    credentials: &Value,
) -> Result<(), String> {
    profile.validate()?;
    let audio = keys.first().map_or("", |k| k.trim());
    validate_key(profile.audio.provider, true, audio, credentials)?;
    if profile.mode == profile::Mode::Raw {
        return Ok(());
    }
    let provider = profile.rewrite.provider;
    let rewrite = keys.get(1).map_or("", |k| k.trim());
    if provider == profile.audio.provider
        && !matches!(provider, Provider::Local | Provider::Compatible)
    {
        if !audio.is_empty() && !rewrite.is_empty() && audio != rewrite {
            return Err("Use one key per provider".into());
        }
        return Ok(());
    }
    validate_key(provider, false, rewrite, credentials)
}

pub async fn save(
    sim: bool,
    mut profile: Profile,
    keys: Vec<String>,
    mic: String,
    days: i64,
    progress: impl Fn(String),
) -> Result<Draft, String> {
    profile.validate()?;
    if ![7, 30, 90, 365].contains(&days) {
        return Err("Choose a retention period".into());
    }
    let db = History::open(sim).map_err(err)?;
    let old = Profile::load(&db)?;
    if profile.mode == profile::Mode::Raw {
        profile.rewrite = old.rewrite.clone();
    }
    let mut credentials = std::collections::HashMap::new();
    for (i, stage) in [&profile.audio, &profile.rewrite].into_iter().enumerate() {
        if stage.provider == Provider::Local || (i == 1 && profile.mode == profile::Mode::Raw) {
            continue;
        }
        let key = keys.get(i).map_or("", |k| k.trim());
        let previous = if i == 0 { &old.audio } else { &old.rewrite };
        if stage.provider == Provider::Compatible && stage.endpoint != previous.endpoint {
            let variable = format!(
                "{}_API_KEY",
                provider::service(stage.provider, i == 0).to_uppercase()
            );
            if std::env::var(&variable).is_ok_and(|v| !v.trim().is_empty()) {
                return Err(format!("Unset {variable} before changing this endpoint"));
            }
            if key.is_empty() && provider::key(stage.provider, i == 0).is_ok_and(|k| !k.is_empty())
            {
                return Err("Enter the key for the new endpoint".into());
            }
        }
        if key.is_empty() {
            continue;
        }
        let name = provider::service(stage.provider, i == 0);
        if credentials
            .insert(name, key)
            .is_some_and(|other| other != key)
        {
            return Err("Use one key per provider".into());
        }
    }
    crate::installer::prepare(&profile, progress).await?;
    for (name, key) in credentials {
        provider::save(name, key).map_err(err)?;
    }
    db.set("mic", &mic).map_err(err)?;
    db.retain(days, now()).map_err(err)?;
    // A saved profile also marks first-launch setup complete.
    db.set(profile::KEY, &serde_json::to_string(&profile).map_err(err)?)
        .map_err(err)?;
    Ok(Draft { profile, mic, days })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivityScope {
    Recent,
    Search(String),
    Insights,
}

#[derive(Default)]
pub struct Activity {
    pub rows: Vec<Entry>,
    pub grid: Vec<Day>,
}

pub struct ActivityUpdate {
    pub rows: Option<Vec<Entry>>,
    pub grid: Option<Vec<Day>>,
}

pub fn activity(
    sim: bool,
    scope: ActivityScope,
    remove: Option<i64>,
) -> Result<ActivityUpdate, String> {
    let db = if remove.is_some() {
        History::open(sim).map_err(err)?
    } else {
        History::open_no_prune(sim).map_err(err)?
    };
    if let Some(id) = remove {
        if id == 0 { db.clear() } else { db.delete(id) }.map_err(err)?;
    }
    let (rows, grid) = match scope {
        ActivityScope::Recent => (Some(db.recent(6).map_err(err)?), None),
        ActivityScope::Search(query) => (Some(db.search(&query).map_err(err)?), None),
        ActivityScope::Insights => (None, Some(db.grid(today()).map_err(err)?)),
    };
    Ok(ActivityUpdate { rows, grid })
}

fn catalog(stage: &Stage) -> Result<String, String> {
    Ok(match stage.provider {
        Provider::Groq => "https://api.groq.com/openai/v1/models".into(),
        Provider::OpenAI => "https://api.openai.com/v1/models".into(),
        Provider::Gemini => "https://generativelanguage.googleapis.com/v1beta/models".into(),
        Provider::Compatible => {
            let mut check = stage.clone();
            check.model = "lookup".into();
            check.validate()?;
            let url = stage.endpoint.trim_end_matches('/');
            let base = url
                .strip_suffix("/audio/transcriptions")
                .or_else(|| url.strip_suffix("/chat/completions"))
                .ok_or("Use a full transcription or chat endpoint, or enter a model manually")?;
            format!("{base}/models")
        }
        Provider::Local => return Err("Select an installed model".into()),
    })
}
fn ids(value: &Value, gemini: bool) -> Vec<String> {
    value[if gemini { "models" } else { "data" }]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            if gemini
                && item["supportedGenerationMethods"]
                    .as_array()
                    .is_some_and(|methods| !methods.iter().any(|m| m == "generateContent"))
            {
                return None;
            }
            let id = item[if gemini { "name" } else { "id" }].as_str()?;
            Some(id.trim_start_matches("models/").to_owned())
        })
        .collect()
}
pub async fn models(
    stage: Stage,
    audio: bool,
    key: String,
    sim: bool,
) -> Result<Vec<String>, String> {
    let url = catalog(&stage)?;
    let gemini = stage.provider == Provider::Gemini;
    let use_saved = if stage.provider == Provider::Compatible && key.trim().is_empty() {
        let profile = Profile::load(&History::open(sim).map_err(err)?)?;
        let saved = if audio {
            profile.audio
        } else {
            profile.rewrite
        };
        saved.provider == Provider::Compatible && saved.endpoint == stage.endpoint
    } else {
        stage.provider != Provider::Compatible
    };
    let key = if key.trim().is_empty() && use_saved {
        provider::key(stage.provider, audio).map_err(|_| "Enter your API key")?
    } else {
        key.trim().to_owned()
    };
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(err)?;
    let mut models = Vec::new();
    let mut token = String::new();
    for _ in 0..10 {
        let mut req = client.get(&url);
        if gemini {
            req = req
                .header("x-goog-api-key", &key)
                .query(&[("pageSize", "1000")]);
            if !token.is_empty() {
                req = req.query(&[("pageToken", &token)])
            }
        } else if !key.is_empty() {
            req = req.bearer_auth(&key)
        }
        let res = req
            .send()
            .await
            .map_err(|_| "Could not connect to provider")?;
        if !res.status().is_success() {
            return Err(format!("Model lookup failed ({})", res.status()));
        }
        let body: Value = res.json().await.map_err(|_| "Invalid model list")?;
        models.extend(ids(&body, gemini));
        token = body["nextPageToken"].as_str().unwrap_or_default().into();
        if !gemini || token.is_empty() {
            break;
        }
    }
    models.sort();
    models.dedup();
    if models.is_empty() {
        return Err("No models returned".into());
    }
    Ok(models)
}

#[test]
fn setup_requires_a_key_for_the_selected_cloud_provider() {
    for provider in [Provider::Groq, Provider::OpenAI, Provider::Gemini] {
        let stage = Stage::new(provider, true);
        let service = provider::service(provider, true);
        let unrelated = json!({"Audio": {"saved": "masked"}});
        let error = validate_transcription(&stage, "  ", &unrelated).unwrap_err();
        assert!(error.contains(service));
        assert!(validate_transcription(&stage, "new-key", &Value::Null).is_ok());
        for source in ["env", "saved"] {
            let credentials = json!({(service): {(source): "masked"}});
            assert!(validate_transcription(&stage, "", &credentials).is_ok());
        }
    }
}

#[test]
fn setup_checks_models_and_endpoints_even_without_a_key() {
    let mut local = Stage::new(Provider::Local, true);
    assert!(validate_transcription(&local, "", &Value::Null).is_ok());
    local.model = "unknown".into();
    assert!(validate_transcription(&local, "", &Value::Null).is_err());

    let mut compatible = Stage::new(Provider::Compatible, true);
    compatible.model = "whisper".into();
    assert!(validate_transcription(&compatible, "", &Value::Null).is_err());
    compatible.endpoint = "http://localhost:8000/v1/audio/transcriptions".into();
    assert!(validate_transcription(&compatible, "", &Value::Null).is_ok());
}

#[test]
fn setup_checks_only_active_stages_and_shares_named_provider_keys() {
    let mut profile = Profile {
        rewrite: Stage::new(Provider::OpenAI, false),
        ..Default::default()
    };
    let keys = ["groq-key".into(), String::new()];
    assert!(validate_setup(&profile, &[], &Value::Null).is_err());
    assert!(validate_setup(&profile, &keys, &Value::Null).is_ok());
    profile.set_mode(profile::Mode::Clean);
    let error = validate_setup(&profile, &keys, &Value::Null).unwrap_err();
    assert!(error.contains("OpenAI"));
    let credentials = json!({"OpenAI": {"saved": "masked"}});
    assert!(validate_setup(&profile, &keys, &credentials).is_ok());

    profile.rewrite = Stage::new(Provider::Groq, false);
    assert!(validate_setup(&profile, &keys, &Value::Null).is_ok());
    let conflicting = ["groq-key".into(), "other-key".into()];
    assert!(validate_setup(&profile, &conflicting, &Value::Null).is_err());
}

#[test]
fn setup_keeps_compatible_endpoint_keys_independent() {
    let stage = |path| Stage {
        provider: Provider::Compatible,
        model: "custom".into(),
        endpoint: format!("https://example.com/v1/{path}"),
    };
    let profile = Profile {
        audio: stage("audio/transcriptions"),
        rewrite: stage("chat/completions"),
        mode: profile::Mode::Clean,
        ..Default::default()
    };
    let keys = ["audio-key".into(), "rewrite-key".into()];
    assert!(validate_setup(&profile, &keys, &Value::Null).is_ok());
    assert!(validate_setup(&profile, &[], &Value::Null).is_ok());
}

#[test]
fn catalogs() {
    let mut stage = Stage::new(Provider::Compatible, true);
    stage.endpoint = "http://example.com/audio/transcriptions".into();
    assert!(catalog(&stage).is_err());
    stage.endpoint = "https://example.com/v1/audio/transcriptions".into();
    assert_eq!(catalog(&stage).unwrap(), "https://example.com/v1/models");
    assert_eq!(
        ids(&json!({"data":[{"id":"whisper"},{}]}), false),
        ["whisper"]
    );
    assert_eq!(
        ids(
            &json!({"models":[{"name":"models/flash"},{"name":"models/embed","supportedGenerationMethods":["embedContent"]}]}),
            true
        ),
        ["flash"]
    );
}

#[test]
fn compatible_discovery_uses_catalog_and_bearer_key() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut stage = Stage::new(Provider::Compatible, false);
    stage.endpoint = format!(
        "http://{}/v1/chat/completions",
        listener.local_addr().unwrap()
    );
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let headers = BufReader::new(&socket)
            .lines()
            .map(Result::unwrap)
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>();
        assert_eq!(headers[0], "GET /v1/models HTTP/1.1");
        assert!(
            headers
                .iter()
                .any(|h| h.eq_ignore_ascii_case("authorization: Bearer sample-key"))
        );
        let data = r#"{"data":[{"id":"z"},{"id":"a"},{"id":"a"}]}"#;
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{data}",
            data.len()
        )
        .unwrap();
    });
    let result = crate::block_on(models(stage, false, "sample-key".into(), true)).unwrap();
    server.join().unwrap();
    assert_eq!(result, ["a", "z"]);
}
