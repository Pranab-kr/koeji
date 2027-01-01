use crate::{
    audio::Recording,
    local::Workers,
    pipe, platform,
    provider::{self, Api},
};
use koeji_core::history::{History, Transcript, now};
use koeji_core::profile::{Mode, Profile, Provider};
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
    pub profile: Profile,
    pub offline: bool,
}
impl Options {
    pub fn force_local(&mut self, name: &str, clean: bool) -> Result<(), String> {
        use koeji_core::profile::{PARAKEET, Stage};
        let mut audio = Stage::new(Provider::Local, true);
        match name {
            "parakeet" => audio.model = PARAKEET.into(),
            "whisper" => {}
            _ => return Err("Choose --local whisper or --local parakeet".into()),
        }
        self.profile = Profile {
            audio,
            rewrite: Stage::new(Provider::Local, false),
            mode: if clean { Mode::Clean } else { Mode::Raw },
            keep_warm: self.profile.keep_warm,
            acceleration: self.profile.acceleration,
            ..Profile::default()
        };
        self.offline = true;
        Ok(())
    }
    fn refresh_profile(&mut self, saved: &Options, next: &Options) {
        if self.offline {
            self.profile.keep_warm = next.profile.keep_warm;
            self.profile.acceleration = next.profile.acceleration;
        } else if saved.profile != next.profile {
            self.profile = next.profile.clone()
        }
    }
    pub fn load(&mut self, db: &History) -> Result<(), String> {
        let get = |key| db.get(key).ok().flatten();
        if let Some(value) = get("shortcut") {
            self.shortcut = value
        }
        self.mic = get("mic").filter(|s| !s.is_empty());
        self.profile = Profile::load(db)?;
        Ok(())
    }
}
impl Default for Options {
    fn default() -> Self {
        Self {
            shortcut: "Ctrl+Alt+K".into(),
            simulated: false,
            mic: None,
            profile: Profile::default(),
            offline: false,
        }
    }
}
pub enum Event {
    Request(Command, Option<oneshot::Sender<Snapshot>>),
    Exit,
    Cleaning(u64),
    Done(u64, Result<(String, String, bool), State>, Box<Workers>),
}
#[derive(Default)]
struct App {
    rules: Rules,
    settings_unavailable: bool,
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
    workers: Box<Workers>,
}

fn running(child: &mut Option<Child>) -> bool {
    child
        .as_mut()
        .is_some_and(|p| matches!(p.try_wait(), Ok(None)))
}
fn show(child: &mut Option<Child>) {
    if running(child) {
        return;
    }
    let result = std::env::current_exe().and_then(|exe| {
        let mut cmd = process::Command::new(exe);
        for name in provider::SERVICES {
            cmd.env_remove(format!("{}_API_KEY", name.to_uppercase()));
        }
        cmd.arg("--pill");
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
        let p = &opt.profile;
        let model = format!("{:?} / {}", p.audio.provider, p.audio.model);
        let rewrite = format!(
            "{:?} · {:?} / {}",
            p.mode, p.rewrite.provider, p.rewrite.model
        );
        let record = Transcript {
            raw,
            text,
            duration_ms: self.duration,
            model: if opt.simulated { "Simulator" } else { &model },
            rewrite: (p.mode != Mode::Raw && !opt.simulated).then_some(rewrite.as_str()),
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
        if self.settings_unavailable {
            return Err(State::Rejected);
        }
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
        show(&mut self.pill);
        if !opt.simulated {
            if !running(&mut self.pill) {
                return Err(State::MicError);
            }
            opt.profile.validate().map_err(|_| State::Rejected)?;
            if opt.profile.audio.provider == Provider::Local {
                crate::local::paths(&opt.profile.audio, true)?;
            } else {
                provider::key(opt.profile.audio.provider, true)?;
            }
            self.recording = Some(Recording::open(opt.mic.as_deref())?);
            self.workers.preload(&opt.profile);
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
        let captured = capture.stop()?;
        let mut workers = std::mem::take(&mut self.workers);
        let profile = opt.profile.clone();

        let mode = opt.profile.mode;
        let clean = opt.profile.prompt().map(str::to_owned);
        let rules = std::mem::take(&mut self.rules);
        self.session.state = State::Transcribing;
        self.job = Some(tokio::spawn(async move {
            let result = async {
                let wav = tokio::task::spawn_blocking(move || captured.into_wav())
                    .await
                    .map_err(|_| State::MicError)??;
                let audio = &profile.audio;
                let stage = &profile.rewrite;
                let raw = if audio.provider == Provider::Local {
                    workers.transcribe(&profile, wav).await?
                } else {
                    Api::new(audio, true)?.transcribe(wav).await?
                };
                if mode == Mode::Clean && filler_only(&raw) {
                    return Err(State::Empty);
                }
                let (text, failed) =
                    rewrite(rules.expand(&raw), clean, mode, async |text, prompt| {
                        let _ = tx.send(Event::Cleaning(id));
                        if stage.provider == Provider::Local {
                            workers.rewrite(&profile, text, prompt).await
                        } else {
                            Api::new(stage, false)?.clean(text, prompt).await
                        }
                    })
                    .await;
                Ok((raw, text, failed))
            }
            .await;
            workers.finish();
            let _ = tx.send(Event::Done(id, result, workers));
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
                // Reap even a still-starting overlay before acknowledging quit.
                // Otherwise it can outlive the daemon and the display server.
                if cmd == Command::Quit
                    && let Some(mut pill) = self.pill.take()
                {
                    let _ = pill.kill();
                    let _ = pill.wait();
                }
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
                    delivery_failure(State::Failed)
                };
                if self.session.state.busy() {
                    return Err(outcome);
                }
                self.session.state = outcome;
                show(&mut self.pill);
            }
            Command::Status | Command::Unload => {}
        }
        Ok(())
    }
}

fn delivery_failure(fallback: State) -> State {
    #[cfg(target_os = "linux")]
    {
        use crate::helpers::{installed, requirement_gaps, session};
        if !requirement_gaps(session(), installed).is_empty() {
            return State::MissingTools;
        }
    }
    fallback
}

fn filler_only(raw: &str) -> bool {
    raw.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .all(|w| {
            matches!(
                w.to_ascii_lowercase().as_str(),
                "um" | "uh" | "umm" | "uhh" | "erm" | "er"
            )
        })
}

#[test]
fn ignore_only_unambiguous_fillers() {
    assert!(filler_only("Um, uh..."));
    assert!(!filler_only("I like it."));
    assert!(!filler_only("You know?"));
}

async fn rewrite(
    expansion: Expansion,
    prompt: Option<String>,
    mode: Mode,
    clean: impl AsyncFnOnce(&str, &str) -> Result<String, State>,
) -> (String, bool) {
    let Some(prompt) = prompt else {
        return (expansion.text, false);
    };
    match clean(&expansion.masked, &prompt).await {
        Ok(text) if !text.trim().is_empty() => {
            let formatted = if matches!(mode, Mode::Clean | Mode::Structured) {
                koeji_core::format::structure_lists(&text)
            } else {
                text
            };
            match expansion.restore(&formatted) {
                Some(output) => (output, false),
                None => (expansion.text, true),
            }
        }
        _ => (expansion.text, true),
    }
}

#[tokio::test(flavor = "current_thread")]
async fn raw_skips_cleanup_and_failed_clean_preserves_text() {
    let raw = rewrite(
        Rules::default().expand("original"),
        None,
        Mode::Raw,
        async |_, _| panic!("unexpected provider call"),
    )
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
            Mode::Clean,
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
            Mode::Clean,
            async |input, _| {
                assert_eq!(input, "hi [[KOEJI_0]]");
                Ok(answer.to_owned())
            },
        )
        .await;
        assert_eq!(result, (expected.to_owned(), failed));
    }
}

pub async fn run(
    mut opt: Options,
    db: Option<History>,
    _standalone: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let server = pipe::bind()
        .map_err(|e| format!("Cannot bind Koeji pipe. Is another daemon running? {e}"))?;
    let (tx, mut rx) = mpsc::unbounded_channel();
    #[cfg(windows)]
    let _hotkey = if _standalone {
        Some(platform::start(&opt.shortcut, tx.clone())?)
    } else {
        None
    };
    tokio::spawn(pipe::listen(server, tx.clone()));
    println!(
        "Koeji {} • {} to start/stop • koeji quit to exit",
        if opt.simulated {
            "simulation"
        } else if opt.profile.mode == Mode::Raw {
            "Raw"
        } else {
            "Rewrite"
        },
        if cfg!(windows) {
            &opt.shortcut
        } else {
            "koeji toggle"
        }
    );
    let mut saved = Options::default();
    if let Some(db) = &db {
        saved.load(db)?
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
        // Never expire a worker during capture. Once idle, also release any
        // unused preload from a cancelled, silent or failed recording.
        let deadline = if app.recording.is_none() {
            app.workers.reconcile(&opt.profile)
        } else {
            None
        };
        let event = tokio::select! {
            _ = async { if let Some(at) = deadline { tokio::time::sleep_until(at).await; } }, if deadline.is_some() => continue,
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
                if let Some(capture)=app.recording.as_mut(){capture.level();}
                match app.recording.as_ref().and_then(Recording::error){
                    Some(State::Limit)=>{
                        if let Err(e)=app.stop(&opt,tx.clone()){
                            app.session.state=e;
                            if e==State::Empty{dismiss_at=Some(Instant::now()+Duration::from_millis(1500));}
                        }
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
            app.settings_unavailable = next.load(db).is_err();
            if !app.settings_unavailable {
                if saved.mic != next.mic {
                    opt.mic = next.mic.clone()
                }
                opt.refresh_profile(&saved, &next);
                saved = next;
            } else {
                revision = None;
            }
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

            Some(Event::Request(cmd, reply)) => {
                if cmd == Command::Unload && !app.session.state.busy() {
                    // Wait for memory mappings to close before the dashboard removes files.
                    let state = if app.workers.unload().await.is_ok() {
                        State::Idle
                    } else {
                        State::LocalError
                    };
                    if let Some(reply) = reply {
                        let _ = reply.send(Snapshot {
                            state,
                            simulated: opt.simulated,
                            clean: opt.profile.mode != Mode::Raw,
                            level: 0,
                        });
                    }
                    continue;
                }
                let mut state = app.request(cmd, &opt, &tx);
                if let Err(error) = state
                    && !matches!(cmd, Command::Copy | Command::Retry)
                {
                    app.session.state = error;
                    state = Ok(());
                }
                let snapshot = Snapshot {
                    state: state.err().unwrap_or(app.session.state),
                    level: app.recording.as_mut().map_or(0, Recording::level),
                    simulated: opt.simulated,
                    clean: opt.profile.mode != Mode::Raw,
                };
                if let Some(reply) = reply {
                    let _ = reply.send(snapshot);
                }
            }
            Some(Event::Cleaning(id)) if app.session.current(id) => {
                app.session.state = State::Cleaning
            }
            Some(Event::Done(id, result, workers)) if app.session.current(id) => {
                app.workers = workers;
                app.job = None;
                match result {
                    Err(e) => app.session.state = e,
                    Ok((raw, text, failed)) => {
                        if !app.session.complete(id, text, failed) {
                            continue;
                        }
                        app.save(&opt, &raw, failed);
                        if !failed {
                            #[cfg(target_os = "linux")]
                            let allowed = app.dest.is_some_and(|d| d.terminal)
                                || crate::focus::editable().await;
                            #[cfg(windows)]
                            let allowed = true;
                            let sent = allowed
                                && platform::paste(
                                    app.session.last.as_deref().unwrap(),
                                    app.dest,
                                    false,
                                );
                            app.session.state = if sent {
                                State::Sent
                            } else if !platform::same_target(app.dest, platform::target()) {
                                delivery_failure(State::Ready)
                            } else {
                                delivery_failure(State::Failed)
                            };
                        }
                    }
                }
            }
            _ => {}
        }
        if matches!(
            app.session.state,
            State::Sent | State::Copied | State::Empty
        ) {
            dismiss_at.get_or_insert_with(|| Instant::now() + Duration::from_millis(1500));
        } else {
            dismiss_at = None;
        }
    }
    Ok(())
}

#[test]
fn offline_override_survives_settings_changes() {
    let saved = Options::default();
    let mut next = saved.clone();
    next.profile.mode = Mode::Structured;
    let mut opt = saved.clone();
    assert!(opt.force_local("unknown", true).is_err());
    for (name, clean) in [("whisper", false), ("parakeet", true)] {
        opt.force_local(name, clean).unwrap();
        opt.refresh_profile(&saved, &next);
        assert!(opt.profile.audio.valid_local(true));
        assert!(opt.profile.rewrite.valid_local(false));
        assert_eq!(opt.profile.prompt().is_some(), clean);
    }
}
