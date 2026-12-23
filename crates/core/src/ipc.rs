use super::{Command, Snapshot};
use std::{
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    ptr::null_mut,
    sync::OnceLock,
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
    System::Threading::*,
};

pub fn user_sid() -> io::Result<&'static str> {
    static SID: OnceLock<String> = OnceLock::new();
    if let Some(id) = SID.get() {
        return Ok(id);
    }
    // A TOKEN_USER followed by a variable-length SID, aligned for the header.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut buf = [0usize; 64];
        let mut size = 0;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as u32,
            &mut size,
        );
        let err = io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 {
            return Err(err);
        }
        let mut ptr = null_mut();
        let user = &*buf.as_ptr().cast::<TOKEN_USER>();
        if ConvertSidToStringSidW(user.User.Sid, &mut ptr) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut n = 0;
        while *ptr.add(n) != 0 {
            n += 1
        }
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, n));
        LocalFree(ptr.cast());
        Ok(SID.get_or_init(|| sid))
    }
}
pub fn address() -> io::Result<String> {
    Ok(format!(r"\\.\pipe\Koeji.{}.v2", user_sid()?))
}
pub fn send(cmd: Command) -> Result<Snapshot, &'static str> {
    let path = address().map_err(|_| "Cannot resolve Windows account")?;
    for _ in 0..40 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(&path)
        {
            Ok(mut file) => {
                let mut data = [0; 4];
                file.write_all(&[cmd as u8])
                    .and_then(|_| file.read_exact(&mut data))
                    .map_err(|_| "Daemon disconnected")?;
                let _ = file.write_all(&[1]);
                return Snapshot::decode(data).ok_or("Bad daemon response");
            }
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                std::thread::sleep(std::time::Duration::from_millis(5))
            }
            Err(_) => return Err("Start koeji-daemon first."),
        }
    }
    Err("Daemon busy")
}
