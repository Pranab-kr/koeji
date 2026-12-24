use cpal::traits::{DeviceTrait, HostTrait};
use koeji_core::{
    history::{History, now, today},
    profile::{self, Profile, Provider, Stage},
    rules::{self, Rules},
};
use koeji_daemon::provider;
use serde_json::{Value, json};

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

#[tauri::command]
pub fn preview_rules(rules: String, input: String) -> Result<String, String> {
    Ok(Rules::parse(&rules)?.expand(&input).text)
}

#[tauri::command]
pub async fn save_rules(sim: bool, rules: String) -> Result<(), String> {
    Rules::parse(&rules)?;
    History::open(sim)
        .map_err(err)?
        .set(rules::KEY, &rules)
        .map_err(err)
}

#[tauri::command]
pub async fn load(sim: bool) -> Result<Value, String> {
    let db = History::open(sim).map_err(err)?;
    let mics: Vec<_> = cpal::default_host()
        .input_devices()
        .map_err(err)
        .into_iter()
        .flatten()
        .filter_map(|d| d.name().ok())
        .collect();
    let mut defaults = json!({});
    for p in [
        Provider::Groq,
        Provider::OpenAI,
        Provider::Gemini,
        Provider::Compatible,
        Provider::Local,
    ] {
        defaults[format!("{p:?}")] = json!([Stage::new(p, true), Stage::new(p, false)]);
    }
    Ok(json!({
        "credentials":provider::credentials(),
        "profile":Profile::load(&db)?,
        "defaults":defaults,
        "shortcut":shortcut(&db),
        "wayland":wayland(),
        "mics":mics,
        "mic":db.get("mic").map_err(err)?.unwrap_or_default(),
        "days":db.days().map_err(err)?,
        "rules":db.get(rules::KEY).map_err(err)?.unwrap_or_else(||"[]".into()),
        "installed":crate::installer::installed(),
        "local":[["ggml-base.bin",profile::PARAKEET],[profile::OPENWHISPR,profile::SPEAKOFLOW,profile::QWEN]]
    }))
}

#[tauri::command]
pub async fn save(
    sim: bool,
    mut profile: Profile,
    keys: Vec<String>,
    mic: String,
    days: i64,
    progress: tauri::ipc::Channel<String>,
) -> Result<(), String> {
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
    db.set(profile::KEY, &serde_json::to_string(&profile).map_err(err)?)
        .map_err(err)?;
    db.set("mic", &mic).map_err(err)?;
    db.retain(days, now()).map_err(err)
}

#[tauri::command]
pub async fn remove_key(name: String) -> Result<Value, String> {
    provider::remove(&name)?;
    Ok(provider::credentials())
}

#[tauri::command]
pub async fn history(sim: bool, query: String, remove: Option<i64>) -> Result<Value, String> {
    let db = History::open(sim).map_err(err)?;
    if let Some(id) = remove {
        if id == 0 { db.clear() } else { db.delete(id) }.map_err(err)?
    }
    let rows: Vec<_> = db
        .search(&query)
        .map_err(err)?
        .into_iter()
        .map(|e| json!({"id":e.id,"text":e.text,"raw":e.raw,"details":e.details}))
        .collect();
    let grid: Vec<_> = db
        .grid(today())
        .map_err(err)?
        .into_iter()
        .map(|d| json!([d.date.to_string(), d.words]))
        .collect();
    Ok(json!({"rows":rows,"grid":grid}))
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
#[tauri::command]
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
    let result =
        tauri::async_runtime::block_on(models(stage, false, "sample-key".into(), true)).unwrap();
    server.join().unwrap();
    assert_eq!(result, ["a", "z"]);
}
