#[cfg(any(windows, target_os = "linux"))]
fn main() -> std::process::ExitCode {
    use koeji_core::{Command, State, ipc};
    use std::process::ExitCode;
    let args: Vec<_> = std::env::args().skip(1).collect();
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
fn main() {
    eprintln!("This prototype requires Windows or Linux.");
}
