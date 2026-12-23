use crate::desktop::Event;
use koeji_core::{Command, ipc};
use std::{
    fs::{self, File, Permissions},
    io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::PathBuf,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixListener,
    sync::{mpsc::UnboundedSender, oneshot},
};

pub struct Server {
    listener: UnixListener,
    path: PathBuf,
    _lock: File,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn bind() -> io::Result<Server> {
    bind_at(ipc::address()?)
}
fn bind_at(path: PathBuf) -> io::Result<Server> {
    let dir = fs::metadata(path.parent().unwrap())?;
    if dir.uid() != unsafe { libc::geteuid() } || dir.mode() & 0o077 != 0 {
        return Err(io::Error::other("Expected private XDG_RUNTIME_DIR"));
    }
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))?;
    lock.try_lock()?;
    if let Ok(meta) = fs::symlink_metadata(&path) {
        use std::os::unix::fs::FileTypeExt;
        if !meta.file_type().is_socket() {
            return Err(io::Error::other("Expected a Unix socket"));
        }
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, Permissions::from_mode(0o600))?;
    Ok(Server {
        listener,
        path,
        _lock: lock,
    })
}
pub async fn listen(server: Server, tx: UnboundedSender<Event>) {
    while let Ok((mut socket, _)) = server.listener.accept().await {
        let tx = tx.clone();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(Duration::from_secs(4), async {
                let cmd = Command::from_id(socket.read_u8().await.ok()? as usize)?;
                let (reply, rx) = oneshot::channel();
                tx.send(Event::Request(cmd, Some(reply))).ok()?;
                let sent = socket.write_all(&rx.await.ok()?.encode()).await;
                if cmd == Command::Quit {
                    let _ = tx.send(Event::Exit);
                }
                sent.ok()
            })
            .await;
        });
    }
}

#[tokio::test(flavor = "current_thread")]
async fn exclusive_private_endpoint() {
    use std::os::unix::fs::DirBuilderExt;
    let root = std::env::temp_dir().join(format!("koeji-test-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let path = root.join("daemon.sock");
    let server = bind_at(path.clone()).unwrap();
    assert!(bind_at(path.clone()).is_err());
    assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let listener = tokio::spawn(listen(server, tx));
    let mut client = tokio::net::UnixStream::connect(&path).await.unwrap();
    client.write_u8(Command::Toggle as u8).await.unwrap();
    let Event::Request(Command::Toggle, Some(reply)) = rx.recv().await.unwrap() else {
        panic!("unexpected request")
    };
    let snapshot = koeji_core::Snapshot::default();
    reply.send(snapshot).unwrap();
    let mut bytes = [0; 4];
    client.read_exact(&mut bytes).await.unwrap();
    assert_eq!(bytes, snapshot.encode());
    listener.abort();
    let _ = listener.await;
    assert!(!path.exists());
    fs::remove_file(root.join("daemon.lock")).unwrap();
    fs::remove_dir(root).unwrap();
}
