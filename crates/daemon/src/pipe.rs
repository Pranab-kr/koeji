use crate::desktop::Event;
use koeji_core::{Command, ipc};
use std::{io, ptr::null_mut, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{NamedPipeServer, ServerOptions},
    sync::{mpsc::UnboundedSender, oneshot},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{Authorization::*, SECURITY_ATTRIBUTES},
};

pub fn bind() -> io::Result<NamedPipeServer> {
    let address = ipc::address()?;
    let acl: Vec<_> = format!("D:P(A;;GA;;;{})\0", ipc::user_sid()?)
        .encode_utf16()
        .collect();
    let mut desc = null_mut();
    // Restrict the pipe to this account and keep the descriptor live through creation.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            acl.as_ptr(),
            1,
            &mut desc,
            null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut attrs = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: desc,
            bInheritHandle: 0,
        };
        let result = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(address, (&raw mut attrs).cast());
        LocalFree(desc);
        result
    }
}
pub async fn listen(mut pipe: NamedPipeServer, tx: UnboundedSender<Event>) {
    loop {
        if pipe.connect().await.is_err() {
            break;
        }
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            let cmd = Command::from_id(pipe.read_u8().await.ok()? as usize)?;
            let (reply, rx) = oneshot::channel();
            tx.send(Event::Request(cmd, Some(reply))).ok()?;
            pipe.write_all(&rx.await.ok()?.encode()).await.ok()?;
            // Wait until the client consumed the response before disconnecting.
            let _ = pipe.read_u8().await;
            if cmd == Command::Quit {
                let _ = tx.send(Event::Exit);
            }
            Some(())
        })
        .await;
        let _ = pipe.disconnect();
    }
}
