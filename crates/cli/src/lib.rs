#[cfg(any(windows, target_os = "linux"))]
pub fn run() -> std::process::ExitCode {
    use koeji_core::{Command, State, ipc};
    use std::process::ExitCode;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "rules") {
        return match manage_rules(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        };
    }
    let Some(cmd) = args
        .first()
        .and_then(|s| Command::parse(s))
        .filter(|_| args.len() == 1)
    else {
        eprintln!("Usage: koeji <{}>", Command::NAMES.join("|"));
        return ExitCode::from(2);
    };
    match ipc::send(cmd).map(|s| s.state) {
        Ok(state)
            if !state.busy()
                && !matches!(
                    state,
                    State::Idle | State::Ready | State::Sent | State::Copied
                ) =>
        {
            eprintln!("{}", state.label());
            ExitCode::FAILURE
        }
        Ok(state) => {
            println!("{state:?}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn run() {
    eprintln!("This prototype requires Windows or Linux.");
}

#[cfg(any(windows, target_os = "linux"))]
fn manage_rules(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    use koeji_core::{
        history::History,
        rules::{KEY, Rules},
    };
    match args {
        [action] if action == "show" => println!(
            "{}",
            History::open(false)?.get(KEY)?.as_deref().unwrap_or("[]")
        ),
        [action, file, rest @ ..]
            if (action == "import" && rest.is_empty())
                || (action == "preview" && rest.len() == 1) =>
        {
            let json = std::fs::read_to_string(file)?;
            let json = json.trim_start_matches('\u{feff}');
            let rules = Rules::parse(json)?;
            if let Some(text) = rest.first() {
                println!("{}", rules.expand(text).text);
            } else {
                History::open(false)?.set(KEY, json)?;
                println!("Saved phrase rules.");
            }
        }
        _ => return Err("Usage: koeji rules preview FILE TEXT | import FILE | show".into()),
    }
    Ok(())
}
