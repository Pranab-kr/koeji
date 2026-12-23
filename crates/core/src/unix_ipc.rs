use super::{Command, Snapshot};
use std::{
    env,
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

pub fn address() -> io::Result<PathBuf> {
    let base = env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| {
            io::Error::other("Start Koeji inside a desktop session with XDG_RUNTIME_DIR")
        })?;
    Ok(base.join("koeji.sock"))
}

pub fn send(cmd: Command) -> Result<Snapshot, &'static str> {
    fn exchange(cmd: Command) -> io::Result<[u8; 4]> {
        let mut socket = UnixStream::connect(address()?)?;
        socket.set_read_timeout(Some(Duration::from_secs(4)))?;
        socket.write_all(&[cmd as u8])?;
        let mut data = [0; 4];
        socket.read_exact(&mut data)?;
        Ok(data)
    }
    Snapshot::decode(exchange(cmd).map_err(|_| "Check koeji-daemon and XDG_RUNTIME_DIR.")?)
        .ok_or("Invalid daemon response")
}
