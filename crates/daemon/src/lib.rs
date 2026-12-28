#[cfg(any(windows, target_os = "linux"))]
mod audio;
#[cfg(any(windows, target_os = "linux"))]
mod desktop;
#[cfg(target_os = "linux")]
mod focus;
pub mod helpers;
#[cfg(any(windows, target_os = "linux"))]
pub mod local;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "unix_pipe.rs")]
mod pipe;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;
#[cfg(any(windows, target_os = "linux"))]
pub mod provider;

#[cfg(any(windows, target_os = "linux"))]
#[tokio::main(flavor = "current_thread")]
pub async fn run(args: Vec<String>, standalone: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut overrides = Vec::new();
    let mut simulated = false;
    let mut clean = false;
    let mut rewriter = None;
    let mut local = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|s| !s.trim().is_empty())
                .ok_or("Missing argument value")
        };
        match arg.as_str() {
            #[cfg(target_os = "linux")]
            "--hotkey" => return Err("Bind 'koeji toggle' in Hyprland or KDE instead.".into()),
            #[cfg(windows)]
            "--hotkey" => overrides.push((arg, value()?)),
            "--mic" | "--model" | "--clean-model" => overrides.push((arg, value()?)),
            "--local" => local = Some(value()?),
            "--rewriter" => rewriter = Some(value()?),
            "--simulate" => simulated = true,
            "--clean" => clean = true,
            "--list-mics" => return audio::list(),
            "--set-key" => {
                let name = args.next().unwrap_or_else(|| "Groq".into());
                let service = provider::SERVICES
                    .into_iter()
                    .find(|s| s.eq_ignore_ascii_case(&name))
                    .ok_or("Expected Groq, OpenAI, Gemini, Audio or Rewrite")?;
                use std::io::IsTerminal;
                let key = if std::io::stdin().is_terminal() {
                    rpassword::prompt_password(format!("{service} key (hidden): "))?
                } else {
                    std::io::read_to_string(std::io::stdin())?
                };
                provider::save(service, key.trim())?;
                #[cfg(windows)]
                println!("Saved to Windows Credential Manager.");
                #[cfg(target_os = "linux")]
                println!("Saved in the Linux kernel keyring. Reconfigure after reboot.");
                return Ok(());
            }
            "--help" => {
                println!(
                    "koeji {}[--local whisper|parakeet] [--rewriter qwen|openwhispr|speakoflow] [--mic NAME] [--model ID] [--clean] [--clean-model ID] [--simulate]\n--version | --setup whisper|parakeet|openwhispr|speakoflow|qwen ... | --list-mics | --set-key [Groq|OpenAI|Gemini|Audio|Rewrite]",
                    if cfg!(windows) {
                        "[--hotkey Ctrl+Alt+K] "
                    } else {
                        ""
                    }
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown option {arg}. See --help.").into()),
        }
    }
    let history = koeji_core::history::History::open(simulated);
    let mut options = desktop::Options {
        simulated,
        ..Default::default()
    };
    let history = match history {
        Ok(db) => {
            options.load(&db)?;
            Some(db)
        }
        Err(_) if simulated => None,
        Err(e) => {
            return Err(
                format!("Cannot load saved provider settings. Check local storage. {e}").into(),
            );
        }
    };
    if rewriter.is_some() {
        if local.is_none() {
            return Err("--rewriter requires --local".into());
        }
        clean = true;
    }
    if clean {
        options.profile.set_mode(koeji_core::profile::Mode::Clean);
    }
    if let Some(name) = local {
        if simulated
            || overrides
                .iter()
                .any(|(flag, _)| matches!(flag.as_str(), "--model" | "--clean-model"))
        {
            return Err(
                "--local cannot be combined with --simulate, --model or --clean-model".into(),
            );
        }
        options.force_local(&name, clean)?;
        local::paths(&options.profile.audio, true).map_err(|_| {
            format!(
                "Open Koeji without --local and set up {name} in Settings → Transcription first."
            )
        })?;
        if clean {
            let key = rewriter.as_deref().unwrap_or("openwhispr");
            let (_, label, file) = koeji_core::profile::REWRITERS
                .into_iter()
                .find(|row| row.0 == key)
                .ok_or("Expected qwen, openwhispr or speakoflow")?;
            options.profile.rewrite.model = file.into();
            println!("Local Clean: {label}");
            local::paths(&options.profile.rewrite, false).map_err(|_| {
                format!(
                    "Open Koeji without --local and set up {label} in Settings → Rewrite first."
                )
            })?;
        }
        println!("Offline only: {name}. Saved provider settings are ignored until restart.");
    }
    for (flag, value) in overrides {
        match flag.as_str() {
            "--hotkey" => options.shortcut = value,
            "--mic" => options.mic = Some(value),
            "--model" => options.profile.audio.model = value,
            "--clean-model" => options.profile.rewrite.model = value,
            _ => unreachable!(),
        }
    }
    desktop::run(options, history, standalone).await
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn run() {
    eprintln!("Windows or Linux is required for this build.");
}
