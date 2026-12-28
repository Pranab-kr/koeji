//! Install only the pinned libraries needed by the Parakeet worker.
use super::{download, verified};
use koeji_daemon::local::parakeet_runtime as runtime;
use std::{fs, io, path::Path};

pub(super) async fn install(
    root: &Path,
    client: &reqwest::Client,
    report: &impl Fn(String),
) -> Result<(), String> {
    let dir = root.join(runtime::DIR);
    report("Checking Parakeet runtime".into());
    if runtime::ready(&dir) {
        return Ok(());
    }
    let (name, hash) = runtime::ARCHIVE;
    let url =
        format!("https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/{name}.tar.bz2");
    let file = download(
        client,
        root,
        &url,
        "Parakeet runtime",
        16 * 1024 * 1024,
        report,
    )
    .await?;
    report("Verifying Parakeet runtime".into());
    if !verified(file.path(), hash) {
        return Err("Parakeet runtime checksum failed. Retry setup.".into());
    }
    unpack(file.reopen().map_err(|e| e.to_string())?, &dir)
        .map_err(|e| format!("Cannot install Parakeet runtime. {e}"))
}

fn unpack(file: fs::File, dir: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(dir) {
        Ok(()) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if !runtime::valid_directory(dir) {
                return Err(io::Error::other(
                    "Use a private, non-linked Parakeet runtime directory.",
                ));
            }
        }
        Err(e) => return Err(e),
    }
    let mut archive = tar::Archive::new(bzip2::read::BzDecoder::new(file));
    let prefix = Path::new(runtime::ARCHIVE.0).join("lib");
    let mut pending = Vec::new();
    // Never unpack arbitrary archive paths, permissions, symlinks or extra DLLs.
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let Some(&(name, hash)) = runtime::FILES.iter().find(|(n, _)| path == prefix.join(n))
        else {
            continue;
        };
        if !entry.header().entry_type().is_file() || pending.iter().any(|(n, _)| n == &name) {
            return Err(io::Error::other("Unexpected runtime entry"));
        }
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        io::copy(&mut entry, &mut temp)?;
        if !verified(temp.path(), hash) {
            return Err(io::Error::other(format!("Checksum failed for {name}")));
        }
        pending.push((name, temp));
    }
    if pending.len() != runtime::FILES.len() {
        return Err(io::Error::other("Incomplete runtime archive"));
    }
    for (name, file) in pending {
        file.persist(dir.join(name))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Downloads the optional Parakeet runtime from GitHub"]
    async fn runtime_install_reuse_repair_and_delete() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(runtime::DIR);
        let client = super::super::download_client().unwrap();
        install(root.path(), &client, &|_| {}).await.unwrap();
        assert!(runtime::ready(&dir));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), runtime::FILES.len());
        install(root.path(), &client, &|step| {
            assert!(step.starts_with("Checking"))
        })
        .await
        .unwrap();
        fs::write(dir.join(runtime::API), b"truncated").unwrap();
        assert!(!runtime::ready(&dir));
        install(root.path(), &client, &|_| {}).await.unwrap();
        assert!(runtime::ready(&dir));
        super::super::remove_files(root.path(), "parakeet").unwrap();
        assert!(!dir.exists());
    }
}
