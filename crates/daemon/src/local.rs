use koeji_core::{
    State,
    profile::{Mode, PARAKEET, Stage},
};
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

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

pub async fn run(stage: &Stage, audio: bool, data: Vec<u8>) -> Result<String, State> {
    let (executable, model) = paths(stage, audio)?;
    let mut cmd = Command::new(executable);
    cmd.arg(model)
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    for name in crate::provider::SERVICES {
        cmd.env_remove(format!("{}_API_KEY", name.to_uppercase()));
    }
    let output = timeout(Duration::from_secs(180), async {
        let mut child = cmd.spawn()?;
        child.stdin.take().unwrap().write_all(&data).await?;
        child.wait_with_output().await
    })
    .await
    .map_err(|_| State::Timeout)?
    .map_err(|_| State::LocalError)?;
    if !output.status.success() {
        return Err(State::LocalError);
    }
    let text = String::from_utf8(output.stdout).map_err(|_| State::LocalError)?;
    if text.trim().is_empty() {
        return Err(State::Empty);
    }
    Ok(text)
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

pub async fn rewrite(stage: &Stage, text: &str, prompt: &str, mode: Mode) -> Result<String, State> {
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
    let edited = run(stage, false, data.to_string().into_bytes()).await?;
    if mode == Mode::Clean && !qualifiers(text).eq(qualifiers(&edited)) {
        return Err(State::LocalError);
    }
    Ok(edited)
}

#[cfg(test)]
mod tests {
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

    // Clean can normalize a spoken time to "10:00 AM". Verify the actual
    // appointment, including the time of day, at both stages of the pipeline.
    fn preserves_meeting(text: &str) -> bool {
        let words = text.to_ascii_lowercase().replace('.', "").replace(',', " ");
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        words.contains("wednesday")
            && words.contains("meeting")
            && [
                "ten in the morning",
                "10 in the morning",
                "10:00 in the morning",
                "10 am",
                "10am",
                "10:00 am",
                "10:00am",
                "ten am",
            ]
            .iter()
            .any(|time| words.contains(&format!("at {time}")))
    }

    #[test]
    fn meeting_time_can_be_formatted_but_not_lost() {
        for (time, expected) in [
            ("at ten in the morning", true),
            ("at 10:00 AM", true),
            ("at 10 a.m.", true),
            ("at 10 PM", false),
            ("at 10:30 AM", false),
            ("and in the morning", false),
            ("at 11 in the morning", false),
        ] {
            assert_eq!(
                preserves_meeting(&format!("Schedule a meeting for Wednesday {time}.")),
                expected
            );
        }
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
        let text = run(&speech, true, wav).await.unwrap();
        println!("{} elapsed {:?}", speech.model, start.elapsed());
        assert!(
            preserves_meeting(&text),
            "unexpected test transcription: {text}"
        );
        let start = std::time::Instant::now();
        let mut stage = Stage::new(Provider::Local, false);
        let key = std::env::var("KOEJI_TEST_REWRITER").unwrap_or_else(|_| "openwhispr".into());
        let (_, label, file) = koeji_core::profile::REWRITERS
            .into_iter()
            .find(|row| row.0 == key)
            .expect("Unknown test rewriter");
        stage.model = file.into();
        let cleaned = rewrite(&stage, &text, &Profile::default().clean, Mode::Clean)
            .await
            .unwrap();
        println!("{label} elapsed {:?}", start.elapsed());
        assert!(
            preserves_meeting(&cleaned),
            "unexpected test rewrite: {cleaned}"
        );
    }
}
