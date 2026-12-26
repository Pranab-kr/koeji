//! Build portable archives from an explicit allowlist. No working data or models.
use anyhow::{Context, Result, bail, ensure};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BINARIES: [&str; 3] = ["koeji", "koeji-speech", "koeji-rewrite"];
const WINDOWS_LIBRARIES: [&str; 4] = [
    "onnxruntime.dll",
    "onnxruntime_providers_shared.dll",
    "sherpa-onnx-c-api.dll",
    "sherpa-onnx-cxx-api.dll",
];
const DOCS: [&str; 6] = [
    "README.md",
    "RELEASE.md",
    "docs/LINUX.md",
    "docs/TESTING.md",
    "docs/rules.example.json",
    "docs/NATIVE.md",
];
const VERSION: &str = "0.1.0-beta.2";

fn validate(path: &Path, windows: bool) -> Result<()> {
    let mut file = File::open(path).with_context(|| {
        format!(
            "Missing {}. Build the release workspace first.",
            path.display()
        )
    })?;
    let mut header = [0; 64];
    file.read_exact(&mut header)?;
    if windows {
        ensure!(&header[..2] == b"MZ", "expected a Windows executable");
        file.seek(SeekFrom::Start(
            u32::from_le_bytes(header[60..64].try_into()?) as u64,
        ))?;
        file.read_exact(&mut header[..6])?;
        ensure!(&header[..6] == b"PE\0\0\x64\x86", "expected x64 Windows PE");
    } else {
        ensure!(
            &header[..6] == b"\x7fELF\x02\x01" && header[18..20] == [62, 0],
            "expected x86_64 Linux ELF"
        );
    }
    Ok(())
}

fn package(platform: &str, bin: &Path, dist: &Path) -> Result<PathBuf> {
    let windows = match platform {
        "linux" => false,
        "windows" => true,
        _ => bail!("Use linux or windows"),
    };
    let prefix = format!("koeji-{VERSION}-{platform}-x86_64");
    let mut files = Vec::new();
    for exe in BINARIES {
        let name = format!("{exe}{}", if windows { ".exe" } else { "" });
        let path = bin.join(&name);
        validate(&path, windows)?;
        files.push((name, path, 0o755));
    }
    if windows {
        for name in WINDOWS_LIBRARIES {
            let path = bin.join(name);
            validate(&path, true)?;
            files.push((name.to_owned(), path, 0o755));
        }
    }
    // Exercise the OS loader before archiving. Both workers reject a missing
    // argument before loading any weights or reading stdin.
    if windows == cfg!(windows) {
        for (_, path, _) in &files[1..BINARIES.len()] {
            let output = std::process::Command::new(path).output()?;
            ensure!(
                !output.status.success()
                    && String::from_utf8_lossy(&output.stderr).contains("missing model"),
                "Cannot start {}. Check native runtime dependencies.",
                path.display()
            );
        }
    }
    for doc in DOCS {
        files.push((doc.to_owned(), PathBuf::from(doc), 0o644));
    }
    if !windows {
        for name in ["koeji.desktop", "koeji-daemon.service"] {
            files.push((
                format!("packaging/{name}"),
                PathBuf::from("packaging/arch").join(name),
                0o644,
            ));
        }
    }
    fs::create_dir_all(dist)?;
    let output = dist.join(format!(
        "{prefix}.{}",
        if windows { "zip" } else { "tar.gz" }
    ));
    let mut tmp = tempfile::NamedTempFile::new_in(dist)?;
    if windows {
        let mut zip = ZipWriter::new(tmp.as_file_mut());
        for (name, path, _) in &files {
            zip.start_file(name, SimpleFileOptions::default())?;
            io::copy(&mut File::open(path)?, &mut zip)?;
        }
        zip.finish()?;
        let mut archive = ZipArchive::new(tmp.reopen()?)?;
        ensure!(archive.len() == files.len(), "invalid ZIP contents");
        for (name, _, _) in &files {
            io::copy(&mut archive.by_name(name)?, &mut io::sink())?;
        }
    } else {
        let mut tar = tar::Builder::new(GzEncoder::new(tmp.as_file_mut(), Compression::default()));
        for (name, path, mode) in &files {
            let file = File::open(path)?;
            let mut header = tar::Header::new_gnu();
            header.set_mode(*mode);
            header.set_size(file.metadata()?.len());
            header.set_cksum();
            tar.append_data(&mut header, format!("{prefix}/{name}"), file)?;
        }
        tar.into_inner()?.finish()?.flush()?;
        let mut archive = tar::Archive::new(GzDecoder::new(tmp.reopen()?));
        let mut entries = archive.entries()?;
        for (name, _, mode) in &files {
            let entry = entries.next().context("missing archive entry")??;
            ensure!(
                entry.path()?.as_ref() == Path::new(&prefix).join(name)
                    && entry.header().mode()? == *mode,
                "invalid tar entry"
            );
        }
        ensure!(entries.next().is_none(), "unexpected archive entry");
    }
    tmp.persist(&output)?;
    Ok(output)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [action, platform] = args.as_slice() else {
        bail!("Usage: cargo run -p xtask -- package linux|windows")
    };
    ensure!(action == "package", "expected package");
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    let path = package(platform, &target.join("release"), Path::new("dist"))?;
    println!("{}", path.display());
    Ok(())
}

#[test]
fn reject_wrong_architecture_and_incomplete_bundles() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("koeji");
    fs::write(&file, [0; 64]).unwrap();
    assert!(validate(&file, false).is_err());
    assert!(validate(&file, true).is_err());
    let mut header = [0; 64];
    header[..6].copy_from_slice(b"\x7fELF\x02\x01");
    header[18] = 62;
    fs::write(&file, header).unwrap();
    validate(&file, false).unwrap();
    assert!(package("linux", root.path(), root.path()).is_err());
}
