#[cfg(any(windows, target_os = "linux"))]
mod audio;
#[cfg(any(windows, target_os = "linux"))]
mod desktop;
#[cfg(any(windows, target_os = "linux"))]
mod groq;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "unix_pipe.rs")]
mod pipe;
#[cfg(any(windows, target_os = "linux"))]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod platform;

#[cfg(any(windows, target_os = "linux"))]
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut overrides = Vec::new();
    let mut simulated = false;
    let mut clean = false;
    let mut args = std::env::args().skip(1);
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
            "--simulate" => simulated = true,
            "--clean" => clean = true,
            "--list-mics" => return audio::list(),
            "--set-key" => {
                use std::io::IsTerminal;
                let key = if std::io::stdin().is_terminal() {
                    rpassword::prompt_password("Groq key (hidden): ")?
                } else {
                    std::io::read_to_string(std::io::stdin())?
                };
                groq::save(key.trim())?;
                #[cfg(windows)]
                println!("Saved to Windows Credential Manager.");
                #[cfg(target_os = "linux")]
                println!("Saved in the Linux kernel keyring. Reconfigure after reboot.");
                return Ok(());
            }
            "--help" => {
                println!(
                    "koeji-daemon {}[--mic NAME] [--model ID] [--clean] [--clean-model ID] [--simulate]\n--list-mics | --set-key",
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
    let history = koeji_core::history::History::open(simulated).ok();
    let mut options = desktop::Options {
        simulated,
        ..Default::default()
    };
    if let Some(db) = &history {
        options.load(db)
    } else {
        eprintln!("Local history unavailable. Results will stay in memory only.")
    }
    options.clean |= clean;
    for (flag, value) in overrides {
        match flag.as_str() {
            "--hotkey" => options.shortcut = value,
            "--mic" => options.mic = Some(value),
            "--model" => options.model = value,
            "--clean-model" => options.clean_model = value,
            _ => unreachable!(),
        }
    }
    desktop::run(options, history).await
}
#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    eprintln!("Windows or Linux is required for this build.");
}
