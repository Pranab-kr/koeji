#[path = "../../parakeet_runtime.rs"]
pub mod parakeet_runtime;

use koeji_core::{
    State,
    profile::{Acceleration, KeepWarm, Mode, PARAKEET, Profile, Stage},
};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

pub fn root() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("KOEJI_LOCAL_DIR") {
        return Some(path.into());
    }
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    let root = if bin.parent()?.ends_with("target") {
        bin.parent()?.parent()?
    } else {
        bin
    };
    // Keep existing portable installs. New installs also work under /usr/bin
    // and survive replacing the application directory on upgrade.
    let portable = root.join("local");
    if portable.is_dir() {
        return Some(portable);
    }
    #[cfg(windows)]
    let data = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Koeji");
    #[cfg(target_os = "linux")]
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))?
        .join("koeji");
    Some(data.join("local"))
}

fn worker(audio: bool) -> Result<PathBuf, State> {
    let mut path = std::env::current_exe().map_err(|_| State::LocalError)?;
    path.pop();
    // Test harnesses may live in deps/ or a per-crate build directory.
    #[cfg(test)]
    {
        if let Some(bin) = std::env::var_os("KOEJI_BIN_DIR") {
            path = PathBuf::from(bin);
        } else if path.ends_with("deps") {
            path.pop();
        } else if let Some(build) = path.ancestors().find(|p| p.ends_with("build")) {
            path = build.parent().ok_or(State::LocalError)?.to_path_buf();
        }
    }
    path.push(if audio {
        "koeji-speech"
    } else {
        "koeji-rewrite"
    });
    #[cfg(windows)]
    path.set_extension("exe");
    Ok(path)
}

pub fn worker_available(audio: bool) -> bool {
    worker(audio).is_ok_and(|p| p.is_file())
}

pub fn paths(stage: &Stage, audio: bool) -> Result<(PathBuf, PathBuf), State> {
    if !stage.valid_local(audio) {
        return Err(State::LocalError);
    }
    let root = root().ok_or(State::LocalError)?;
    let executable = worker(audio)?;
    if stage.model == koeji_core::profile::SPEAKOFLOW
        && !root.join("speakoflow-prompt.txt").is_file()
    {
        return Err(State::LocalError);
    }
    let model = if stage.model == PARAKEET {
        if !parakeet_runtime::present(&root.join(parakeet_runtime::DIR)) {
            return Err(State::LocalError);
        }
        for file in ["decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"] {
            if !root.join(file).is_file() {
                return Err(State::LocalError);
            }
        }
        root.join("encoder.int8.onnx")
    } else {
        root.join(&stage.model)
    };
    if !root.is_absolute() || !executable.is_file() || !model.is_file() {
        return Err(State::LocalError);
    }
    Ok((executable, model))
}

/// The session job owns these children while inference is in progress. Dropping
/// a cancelled job kills them even if a native library is blocked inside a call.
#[derive(Default)]
pub(crate) struct Workers {
    speech: Option<Worker>,
    rewrite: Option<Worker>,
    finished: Option<tokio::time::Instant>,
}

struct Worker {
    child: tokio::process::Child,
    model: PathBuf,
    gpu: bool,
    ready: bool,
    preference: Acceleration,
}

impl Worker {
    fn start(
        executable: &std::path::Path,
        model: &std::path::Path,
        gpu: bool,
        preference: Acceleration,
    ) -> std::io::Result<Self> {
        #[cfg(windows)]
        let variant = executable.with_file_name(format!(
            "{}-vulkan.exe",
            executable.file_stem().unwrap().to_string_lossy()
        ));
        #[cfg(windows)]
        let executable = if gpu && variant.is_file() {
            &variant
        } else {
            executable
        };
        // Avoid a Windows loader dialog on machines without a Vulkan driver.
        #[cfg(windows)]
        if gpu
            && !std::env::var_os("SystemRoot")
                .is_some_and(|root| PathBuf::from(root).join("System32/vulkan-1.dll").is_file())
        {
            return Err(std::io::Error::other("Vulkan loader unavailable"));
        }
        let mut cmd = Command::new(executable);
        cmd.arg(model)
            .arg("--serve")
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        if gpu {
            cmd.arg("--gpu");
            #[cfg(target_os = "linux")]
            if std::env::var_os("__NV_PRIME_RENDER_OFFLOAD").is_none() {
                // On Optimus laptops the NVIDIA layer puts the discrete GPU first.
                cmd.env("__NV_PRIME_RENDER_OFFLOAD", "1");
            }
        } else {
            // llama.cpp can skip Vulkan registration altogether. Whisper's
            // older GGML only recognizes the device visibility setting.
            cmd.env("GGML_DISABLE_VULKAN", "1")
                .env("GGML_VK_VISIBLE_DEVICES", "");
        }
        for name in crate::provider::SERVICES {
            cmd.env_remove(format!("{}_API_KEY", name.to_uppercase()));
        }
        Ok(Self {
            child: cmd.spawn()?,
            model: model.into(),
            gpu,
            ready: false,
            preference,
        })
    }

    async fn request(&mut self, data: &[u8]) -> std::io::Result<String> {
        if !self.ready {
            let mut hello = [0; 4];
            self.child
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut hello)
                .await?;
            if &hello != b"KJ01" {
                return Err(std::io::Error::other("incompatible worker"));
            }
            self.ready = true;
        }
        let input = self.child.stdin.as_mut().unwrap();
        input.write_u32_le(data.len() as u32).await?;
        input.write_all(data).await?;
        let output = self.child.stdout.as_mut().unwrap();
        let len = output.read_u32_le().await? as usize;
        if len > 4 * 1024 * 1024 {
            return Err(std::io::Error::other("oversized worker response"));
        }
        let mut bytes = vec![0; len];
        output.read_exact(&mut bytes).await?;
        String::from_utf8(bytes).map_err(std::io::Error::other)
    }
}

impl Workers {
    /// Start loading after microphone capture begins. No audio or text is
    /// sent until the recording passes the speech gate. Startup failures take
    /// the normal bounded retry path when we actually need the model.
    pub fn preload(&mut self, profile: &Profile) {
        if profile.keep_warm == KeepWarm::Off {
            return;
        }
        for (slot, stage, audio) in [
            (&mut self.speech, &profile.audio, true),
            (&mut self.rewrite, &profile.rewrite, false),
        ] {
            if slot.is_none()
                && (audio || profile.mode != Mode::Raw)
                && let Ok((executable, model)) = paths(stage, audio)
            {
                let gpu = profile.acceleration == Acceleration::Auto && stage.model != PARAKEET;
                *slot = Worker::start(&executable, &model, gpu, profile.acceleration).ok();
            }
        }
    }

    pub fn finish(&mut self) {
        self.finished = Some(tokio::time::Instant::now());
    }

    /// Re-evaluate the original idle deadline when a setting changes.
    pub fn reconcile(&mut self, profile: &Profile) -> Option<tokio::time::Instant> {
        for (slot, stage, audio) in [
            (&mut self.speech, &profile.audio, true),
            (&mut self.rewrite, &profile.rewrite, false),
        ] {
            if let Some(worker) = slot
                && (!worker.ready
                    || worker.preference != profile.acceleration
                    || (!audio && profile.mode == Mode::Raw)
                    || !stage.valid_local(audio)
                    || !worker.model.ends_with(if stage.model == PARAKEET {
                        "encoder.int8.onnx"
                    } else {
                        &stage.model
                    }))
            {
                *slot = None;
            }
        }
        if self.speech.is_none() && self.rewrite.is_none() {
            return None;
        }
        let deadline = self.finished? + profile.keep_warm.duration()?;
        if deadline <= tokio::time::Instant::now() {
            *self = Self::default();
            return None;
        }
        Some(deadline)
    }

    pub async fn unload(&mut self) -> std::io::Result<()> {
        for mut worker in [self.speech.take(), self.rewrite.take()]
            .into_iter()
            .flatten()
        {
            worker.child.kill().await?;
        }
        Ok(())
    }

    pub async fn transcribe(&mut self, profile: &Profile, wav: Vec<u8>) -> Result<String, State> {
        self.run(profile, true, wav).await
    }

    async fn run(
        &mut self,
        profile: &Profile,
        audio: bool,
        data: Vec<u8>,
    ) -> Result<String, State> {
        let (stage, slot) = if audio {
            (&profile.audio, &mut self.speech)
        } else {
            (&profile.rewrite, &mut self.rewrite)
        };
        let (executable, model) = paths(stage, audio)?;
        if data.len() > 32 * 1024 * 1024 {
            return Err(State::LocalError);
        }
        let preference = profile.acceleration;
        let mut cached = slot
            .take()
            .filter(|w| w.model == model && w.preference == preference);
        let gpu = preference == Acceleration::Auto && stage.model != PARAKEET;
        // A failed GPU request is retried locally once. Reuse a successful CPU
        // fallback for the rest of its warm lifetime, including CPU-only builds.
        timeout(Duration::from_secs(180), async {
            let first_gpu = cached.as_ref().map_or(gpu, |w| w.gpu);
            let retry = first_gpu || cached.is_some();
            for attempt in 0..=usize::from(retry) {
                let gpu = attempt == 0 && first_gpu;
                let attempt = async {
                    let mut worker = match cached.take() {
                        Some(w) => w,
                        None => Worker::start(&executable, &model, gpu, preference)?,
                    };
                    let text = worker.request(&data).await?;
                    Ok::<_, std::io::Error>((worker, text))
                };
                let result = if gpu {
                    timeout(Duration::from_secs(90), attempt)
                        .await
                        .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))
                        .and_then(|v| v)
                } else {
                    attempt.await
                };
                if let Ok((worker, text)) = result {
                    if profile.keep_warm != KeepWarm::Off {
                        *slot = Some(worker);
                    }
                    return if text.trim().is_empty() {
                        Err(State::Empty)
                    } else {
                        Ok(text)
                    };
                }
            }
            Err(State::LocalError)
        })
        .await
        .map_err(|_| State::Timeout)?
    }
}

// Small local models sometimes paraphrase even when told to correct punctuation.
// Preserve the order of explicit English deadline qualifiers and negations.
fn qualifiers(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .filter(|s| {
            matches!(
                s.as_str(),
                "by" | "before" | "after" | "until" | "within" | "not" | "never" | "without"
            )
        })
}

impl Workers {
    pub async fn rewrite(
        &mut self,
        profile: &Profile,
        text: &str,
        prompt: &str,
    ) -> Result<String, State> {
        let stage = &profile.rewrite;
        let mode = profile.mode;
        let prompt = if stage.model == koeji_core::profile::OPENWHISPR {
            koeji_core::profile::CLEAN
        } else {
            prompt
        };
        let instruction = if mode == Mode::Clean
            && prompt == koeji_core::profile::CLEAN
            && !text.contains("[[KOEJI_")
        {
            prompt.to_owned()
        } else {
            crate::provider::instruction(prompt)
        };
        let data = serde_json::json!({
            "prompt": instruction,
            "text": if stage.model==koeji_core::profile::SPEAKOFLOW {text.to_owned()}else{crate::provider::transcript(text)},
            "clean": mode == Mode::Clean,
        });
        let edited = self
            .run(profile, false, data.to_string().into_bytes())
            .await?;
        if mode == Mode::Clean && !qualifiers(text).eq(qualifiers(&edited)) {
            return Err(State::LocalError);
        }
        Ok(edited)
    }
}

#[cfg(test)]
#[path = "../../../tests/support/meeting.rs"]
mod meeting;

#[cfg(test)]
mod tests {
    use super::meeting::preserves_meeting;
    use super::*;
    use koeji_core::profile::{Profile, Provider};
    #[test]
    fn clean_detects_changed_deadlines_and_negation() {
        assert!(!qualifiers("Send by Monday").eq(qualifiers("Send on Monday")));
        assert!(!qualifiers("Do not ship").eq(qualifiers("Do ship")));
        assert!(qualifiers("By Monday, before noon").eq(qualifiers("by Monday before noon.")));
    }
    #[test]
    fn local_never_constructs_cloud_client() {
        for audio in [true, false] {
            let stage = Stage::new(Provider::Local, audio);
            assert!(matches!(
                crate::provider::Api::new(&stage, audio),
                Err(State::LocalError)
            ));
            assert!(stage.valid_local(audio));
            assert!(!stage.valid_local(!audio));
        }
        let mut stage = Stage::new(Provider::Local, true);
        stage.model = "../unexpected.bin".into();
        assert_eq!(paths(&stage, true), Err(State::LocalError));
        stage.model = PARAKEET.into();
        assert!(stage.valid_local(true));
        assert!(!stage.valid_local(false));
        stage.endpoint = "https://example.test".into();
        assert!(!stage.valid_local(true));
    }

    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "current_thread")]
    async fn warm_workers_follow_idle_timer_and_settings() {
        let mut profile = Profile {
            audio: Stage::new(Provider::Local, true),
            mode: Mode::Clean,
            ..Profile::default()
        };
        let stand_in = |model: &str| Worker {
            child: Command::new("cat")
                .stdin(Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .unwrap(),
            model: model.into(),
            gpu: false,
            ready: true,
            preference: Acceleration::Auto,
        };
        let mut workers = Workers {
            speech: Some(stand_in(&profile.audio.model)),
            rewrite: Some(stand_in(&profile.rewrite.model)),
            ..Workers::default()
        };
        workers.finish();
        let start = workers.finished.unwrap();
        assert_eq!(
            workers.reconcile(&profile),
            Some(start + Duration::from_secs(300))
        );
        profile.keep_warm = KeepWarm::ThirtyMinutes;
        assert_eq!(
            workers.reconcile(&profile),
            Some(start + Duration::from_secs(1800))
        );
        workers.finished = Some(start - Duration::from_secs(301));
        profile.keep_warm = KeepWarm::UntilQuit;
        assert_eq!(workers.reconcile(&profile), None);
        assert!(workers.speech.is_some() && workers.rewrite.is_some());
        profile.mode = Mode::Raw;
        workers.reconcile(&profile);
        assert!(workers.speech.is_some() && workers.rewrite.is_none());
        profile.keep_warm = KeepWarm::FiveMinutes;
        assert_eq!(workers.reconcile(&profile), None);
        assert!(workers.speech.is_none());

        for (model, acceleration) in [
            (PARAKEET, Acceleration::Auto),
            ("ggml-base.bin", Acceleration::Cpu),
        ] {
            workers.speech = Some(stand_in("ggml-base.bin"));
            workers.finish();
            profile.audio.model = model.into();
            profile.acceleration = acceleration;
            workers.reconcile(&profile);
            assert!(workers.speech.is_none());
        }
        workers.speech = Some(stand_in("ggml-base.bin"));
        workers.speech.as_mut().unwrap().ready = false;
        workers.reconcile(&Profile {
            audio: Stage::new(Provider::Local, true),
            ..Profile::default()
        });
        assert!(workers.speech.is_none(), "discard preloads after cancel");
        workers.speech = Some(stand_in("ggml-base.bin"));
        workers.unload().await.unwrap();
        assert!(workers.speech.is_none());
    }

    #[tokio::test(flavor = "current_thread")]
    #[ignore = "Requires local models and synthetic Wednesday WAV"]
    async fn local_round_trip() {
        let mut speech = Stage::new(Provider::Local, true);
        if std::env::var_os("KOEJI_TEST_PARAKEET").is_some() {
            speech.model = PARAKEET.into()
        }
        let wav = std::fs::read(std::env::var_os("KOEJI_TEST_WAV").unwrap()).unwrap();
        let start = std::time::Instant::now();
        let mut workers = Workers::default();
        let mut profile = Profile {
            audio: speech.clone(),
            mode: Mode::Clean,
            ..Profile::default()
        };
        if std::env::var_os("KOEJI_TEST_CPU").is_some() {
            profile.acceleration = Acceleration::Cpu;
        }
        let mut stage = Stage::new(Provider::Local, false);
        let key = std::env::var("KOEJI_TEST_REWRITER").unwrap_or_else(|_| "openwhispr".into());
        let (_, label, file) = koeji_core::profile::REWRITERS
            .into_iter()
            .find(|row| row.0 == key)
            .expect("Unknown test rewriter");
        stage.model = file.into();
        profile.rewrite = stage;
        workers.preload(&profile);
        let text = workers.transcribe(&profile, wav.clone()).await.unwrap();
        println!("{} elapsed {:?}", speech.model, start.elapsed());
        assert!(
            preserves_meeting(&text),
            "unexpected test transcription: {text}"
        );
        let start = std::time::Instant::now();
        let cleaned = workers
            .rewrite(&profile, &text, &profile.clean)
            .await
            .unwrap();
        println!("{label} elapsed {:?}", start.elapsed());
        assert!(
            preserves_meeting(&cleaned),
            "unexpected test rewrite: {cleaned}"
        );
        workers.finish();
        assert!(workers.reconcile(&profile).is_some());
        let running = |workers: &Workers| {
            [&workers.speech, &workers.rewrite].map(|slot| {
                let worker = slot.as_ref().unwrap();
                (worker.child.id().unwrap(), worker.gpu)
            })
        };
        let initial = running(&workers);
        println!("Speech and rewrite (pid, GPU): {initial:?}");
        if profile.acceleration == Acceleration::Cpu
            || std::env::var_os("KOEJI_TEST_EXPECT_FALLBACK").is_some()
        {
            assert!(initial.iter().all(|(_, gpu)| !gpu));
        }
        let start = std::time::Instant::now();
        workers.preload(&profile);
        let text = workers.transcribe(&profile, wav).await.unwrap();
        assert!(preserves_meeting(&text));
        let edited = workers
            .rewrite(&profile, &text, &profile.clean)
            .await
            .unwrap();
        assert!(preserves_meeting(&edited));
        assert_eq!(initial, running(&workers));
        println!("Warm round trip elapsed {:?}", start.elapsed());
        workers.unload().await.unwrap();
    }
}
