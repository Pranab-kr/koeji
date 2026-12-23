#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(any(windows, target_os = "linux"))]
mod desktop;
#[cfg(any(windows, target_os = "linux"))]
fn main() {
    desktop::run(std::env::args().nth(1).as_deref() == Some("--pill"))
}
#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    eprintln!("This prototype requires Windows or Linux.");
}
#[cfg(any(windows, target_os = "linux"))]
mod dashboard;
