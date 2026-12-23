use crate::{
    audio::Recording,
    groq::{self, Groq},
    pipe, platform,
};
use koeji_core::history::{History, Transcript, now};
use koeji_core::rules::{self, Expansion, Rules};

use koeji_core::{Command, SAMPLE, Session, Snapshot, State};
use std::{
    process::{self, Child},
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

#[derive(Clone)]
pub struct Options {
    pub shortcut: String,
    pub simulated: bool,
    pub mic: Option<String>,
    pub model: String,
    pub clean: bool,
    pub clean_model: String,
}
impl Options {
    pub fn load(&mut self, db: &History) {
        let get = |key| db.get(key).ok().flatten();
        if let Some(value) = get("shortcut") {
            self.shortcut = value
        }
        self.mic = get("mic").filter(|s| !s.is_empty());
        self.clean = get("clean").as_deref() == Some("1");
        if let Some(value) = get("model") {
            self.model = value
        }
        if let Some(value) = get("clean_model") {
            self.clean_model = value
        }
    }
}
impl Default for Options {
    fn default() -> Self {
        Self {
            shortcut: "Ctrl+Alt+K".into(),
            simulated: false,
            mic: None,
            model: "whisper-large-v3-turbo".into(),
            clean: false,
            clean_model: "openai/gpt-oss-20b".into(),
        }
    }
}
pub enum Event {
    Request(Command, Option<oneshot::Sender<Snapshot>>),
    #[cfg(windows)]
    Dashboard,
    Exit,
    Cleaning(u64),
    Done(u64, Result<(String, String, bool), State>),
}
#[derive(Default)]
struct App {
    rules: Rules,
    db: Option<History>,
    started: Option<Instant>,
    duration: i64,
    unsaved: bool,
    session: Session,
    id: u64,
    recording: Option<Recording>,
    dest: Option<platform::Target>,
    job: Option<JoinHandle<()>>,
    pill: Option<Child>,
    #[cfg(windows)]
    dashboard: Option<Child>,
}

fn running(child: &mut Option<Child>) -> bool {
    child
        .as_mut()
        .is_some_and(|p| matches!(p.try_wait(), Ok(None)))
}
fn show(child: &mut Option<Child>, pill: bool) {
    if running(child) {
        return;
    }
    let result = std::env::current_exe().and_then(|exe| {
        let mut cmd = process::Command::new(
            exe.with_file_name(format!("koeji-ui{}", std::env::consts::EXE_SUFFIX)),
        );
        cmd.env_remove("GROQ_API_KEY");
        if pill {
            cmd.arg("--pill");
        }
        cmd.spawn()
    });
    match result {
        Ok(p) => *child = Some(p),
        Err(e) => eprintln!("Build the entire workspace to run the UI. {e}"),
    }
}
impl App {
    fn save(&mut self, opt: &Options, raw: &str, failed: bool) {
        let Some(text) = self.session.last.as_deref() else {
            return;
        };
        let record = Transcript {
            raw,
            text,
            duration_ms: self.duration,
            model: if opt.simulated {
                "Simulator"
            } else {
                &opt.model
            },
            rewrite: (opt.clean && !opt.simulated).then_some(opt.clean_model.as_str()),
            failed,
        };
        self.unsaved = self
            .db
            .as_ref()
            .is_none_or(|db| db.add(record, now()).is_err());
        if self.unsaved {
            eprintln!("Could not save history. Copy last is available in memory.")
        }
    }
    fn start(&mut self, opt: &Options) -> Result<(), State> {
        let Some(id) = self.session.begin() else {
            return Ok(());
        };
        self.id = id;
        self.rules = self
            .db
            .as_ref()
            .map(|db| db.get(rules::KEY))
            .transpose()
            .map_err(|_| State::Failed)?
            .flatten()
            .map(|json| Rules::parse(&json))
            .transpose()
            .map_err(|_| State::Failed)?
            .unwrap_or_default();
        #[cfg(windows)]
        {
            self.dest = platform::capture_target();
        }
        #[cfg(target_os = "linux")]
        {
            self.dest = platform::target();
        }
        show(&mut self.pill, true);
        if !opt.simulated {
            if !running(&mut self.pill) {
                return Err(State::MicError);
            }
            groq::key()?;
            self.recording = Some(Recording::open(opt.mic.as_deref())?);
        }
        self.started = Some(Instant::now());
        self.session.state = State::Recording;
        Ok(())
    }
    fn stop(&mut self, opt: &Options, tx: mpsc::UnboundedSender<Event>) -> Result<(), State> {
        if self.session.state != State::Recording {
            return Ok(());
        }
        let id = self.id;
        self.duration = self
            .started
            .take()
            .map_or(0, |t| t.elapsed().as_millis() as i64);
        if opt.simulated {
            self.session
                .complete(id, self.rules.expand(SAMPLE).text, false);
            self.save(opt, SAMPLE, false);
            return Ok(());
        }
        let capture = self.recording.take().ok_or(State::MicError)?;
        let wav = capture.finish()?;
        let api = Groq::new(groq::key()?)?;
        let model = opt.model.clone();
        let clean = opt.clean.then(|| opt.clean_model.clone());
        let rules = std::mem::take(&mut self.rules);
        self.session.state = State::Transcribing;
        self.job = Some(tokio::spawn(async move {
            let result = async {
                let raw = api.transcribe(wav, &model).await?;
                let (text, failed) = rewrite(rules.expand(&raw), clean, async |text, model| {
                    let _ = tx.send(Event::Cleaning(id));
                    api.clean(text, model).await
                })
                .await;
                Ok((raw, text, failed))
            }
            .await;
            let _ = tx.send(Event::Done(id, result));
        }));
        Ok(())
    }
    fn request(
        &mut self,
        cmd: Command,
        opt: &Options,
        tx: &mpsc::UnboundedSender<Event>,
    ) -> Result<(), State> {
        match cmd {
            Command::Start => self.start(opt)?,
            Command::Toggle if self.session.state != State::Recording => self.start(opt)?,
            Command::Toggle | Command::Stop => self.stop(opt, tx.clone())?,
            Command::Cancel | Command::Quit => {
                self.recording = None;
                if let Some(job) = self.job.take() {
                    job.abort()
                }
                self.session.cancel();
            }
            Command::Copy | Command::Retry => {
                if !self.unsaved
                    && let Some(db) = &self.db
                {
                    self.session.last = db.last().map_err(|_| State::NoLast)?;
                }
                let text = self.session.last.as_deref().ok_or(State::NoLast)?;
                let outcome = if cmd == Command::Copy {
                    if platform::copy(text) {
                        State::Copied
                    } else {
                        State::Failed
                    }
                } else if self.session.state.busy() {
                    return Err(State::Failed);
                } else if platform::paste(text, platform::target(), true) {
                    State::Sent
                } else {
                    State::Failed
                };
                if self.session.state.busy() {
                    return Err(outcome);
                }
                self.session.state = outcome;
                show(&mut self.pill, true);
            }
            Command::Status => {}
        }
        Ok(())
    }
}

async fn rewrite(
    expansion: Expansion,
    model: Option<String>,
    clean: impl AsyncFnOnce(&str, &str) -> Result<String, State>,
) -> (String, bool) {
    let Some(model) = model else {
        return (expansion.text, false);
    };
    match clean(&expansion.masked, &model).await {
        Ok(text) if !text.trim().is_empty() => match expansion.restore(&text) {
            Some(output) => (output, false),
            None => (expansion.text, true),
        },
        _ => (expansion.text, true),
    }
}

#[tokio::test(flavor = "current_thread")]
async fn raw_skips_cleanup_and_failed_clean_preserves_text() {
    let raw = rewrite(Rules::default().expand("original"), None, async |_, _| {
        panic!("unexpected provider call")
    })
    .await;
    assert_eq!(raw, ("original".into(), false));
    for result in [
        Err(State::Timeout),
        Err(State::RateLimited),
        Ok(String::new()),
    ] {
        let fallback = rewrite(
            Rules::default().expand("original"),
            Some("model".into()),
            async move |_, _| result,
        )
        .await;
        assert_eq!(fallback, ("original".into(), true));
    }
}

#[tokio::test(flavor = "current_thread")]
async fn clean_protects_snippets_and_falls_back_to_expansion() {
    let rules =
        Rules::parse(r#"[{"kind":"snippet","trigger":"signature","replacement":"Regards,\nSam"}]"#)
            .unwrap();
    for (answer, expected, failed) in [
        ("Hi! [[KOEJI_0]]", "Hi! Regards,\nSam", false),
        ("Hi!", "hi Regards,\nSam", true),
    ] {
        let result = rewrite(
            rules.expand("hi signature"),
            Some("model".into()),
            async |input, _| {
                assert_eq!(input, "hi [[KOEJI_0]]");
                Ok(answer.to_owned())
            },
        )
        .await;
        assert_eq!(result, (expected.to_owned(), failed));
    }
}

pub async fn run(mut opt: Options, db: Option<History>) -> Result<(), Box<dyn std::error::Error>> {
    let server = pipe::bind()
        .map_err(|e| format!("Cannot bind Koeji pipe. Is another daemon running? {e}"))?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    #[cfg(windows)]
    let _tray = platform::start(&opt.shortcut, tx.clone())?;
    tokio::spawn(pipe::listen(server, tx.clone()));
    println!(
        "Koeji {} • {} to start/stop • koeji quit to exit",
        if opt.simulated {
            "simulation"
        } else if opt.clean {
            "Groq Clean"
        } else {
            "Groq Raw"
        },
        if cfg!(windows) {
            &opt.shortcut
        } else {
            "koeji toggle"
        }
    );
    let mut saved = Options::default();
    if let Some(db) = &db {
        saved.load(db)
    }
    let mut revision = None;
    let mut epoch = db
        .as_ref()
        .and_then(|db| db.get("clear_epoch").ok().flatten());
    let mut app = App {
        db,
        ..App::default()
    };
    let mut expiry = tokio::time::interval(Duration::from_secs(3600));
    let mut dismiss_at = None;
    let mut monitor = tokio::time::interval(Duration::from_millis(100));
    monitor.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let event = tokio::select! {
            e=rx.recv()=>e,
            _=expiry.tick()=>{
                if let Some(db)=&app.db && db.prune(now()).unwrap_or(0)>0{revision=None;}
                Some(Event::Request(Command::Status,None))
            }
            _=monitor.tick(),if app.recording.is_some() || dismiss_at.is_some()=>{
                // If the recording indicator exits, discard the unsent audio.
                if app.recording.is_some() && !running(&mut app.pill){
                    app.recording=None;
                    app.session.cancel();
                    continue;
                }
                if dismiss_at.is_some_and(|deadline|Instant::now()>=deadline){
                    app.session.cancel();
                    dismiss_at=None;
                }
                match app.recording.as_ref().and_then(Recording::error){
                    Some(State::Limit)=>{
                        if let Err(e)=app.stop(&opt,tx.clone()){app.session.state=e;}
                    }
                    Some(error)=>{app.recording=None;app.session.state=error;}
                    None=>{}
                }
                continue
            }
        };
        if let Some(db) = &app.db
            && !app.session.state.busy()
            && let Ok(version) = db.revision()
            && revision != Some(version)
        {
            revision = Some(version);
            let mut next = Options::default();
            next.load(db);
            if saved.mic != next.mic {
                opt.mic = next.mic.clone()
            }
            if saved.model != next.model {
                opt.model = next.model.clone()
            }
            if saved.clean_model != next.clean_model {
                opt.clean_model = next.clean_model.clone()
            }
            if saved.clean != next.clean {
                opt.clean = next.clean
            }
            saved = next;
            let current = db.get("clear_epoch").ok().flatten();
            if current != epoch {
                app.unsaved = false;
                epoch = current;
            }
            if !app.unsaved {
                let last = db.last().ok().flatten();
                if app.session.last != last && app.session.state.recoverable() {
                    app.session.cancel()
                }
                app.session.last = last;
            }
        }
        match event {
            Some(Event::Exit) | None => break,
            #[cfg(windows)]
            Some(Event::Dashboard) => show(&mut app.dashboard, false),
            Some(Event::Request(cmd, reply)) => {
                let mut state = app.request(cmd, &opt, &tx);
                if let Err(error) = state
                    && !matches!(cmd, Command::Copy | Command::Retry)
                {
                    app.session.state = error;
                    state = Ok(());
                }
                let snapshot = Snapshot {
                    state: state.err().unwrap_or(app.session.state),
                    level: app.recording.as_ref().map_or(0, Recording::level),
                    simulated: opt.simulated,
                    clean: opt.clean,
                };
                if let Some(reply) = reply {
                    let _ = reply.send(snapshot);
                }
            }
            Some(Event::Cleaning(id)) if app.session.current(id) => {
                app.session.state = State::Cleaning
            }
            Some(Event::Done(id, result)) if app.session.current(id) => {
                app.job = None;
                match result {
                    Err(e) => app.session.state = e,
                    Ok((raw, text, failed)) => {
                        if !app.session.complete(id, text, failed) {
                            continue;
                        }
                        app.save(&opt, &raw, failed);
                        if !failed {
                            let sent = platform::paste(
                                app.session.last.as_deref().unwrap(),
                                app.dest,
                                false,
                            );
                            app.session.state = if sent {
                                State::Sent
                            } else if !platform::same_target(app.dest, platform::target()) {
                                State::Ready
                            } else {
                                State::Failed
                            };
                        }
                    }
                }
            }
            _ => {}
        }
        if matches!(app.session.state, State::Sent | State::Copied) {
            dismiss_at.get_or_insert_with(|| Instant::now() + Duration::from_secs(5));
        } else {
            dismiss_at = None;
        }
    }
    Ok(())
}
