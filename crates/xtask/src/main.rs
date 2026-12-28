//! Build portable archives from an explicit allowlist. No working data or models.
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BINARIES: [&str; 3] = ["koeji", "koeji-speech", "koeji-rewrite"];
const WINDOWS_VULKAN_WORKERS: [&str; 2] = ["koeji-speech-vulkan", "koeji-rewrite-vulkan"];
const DOCS: [&str; 4] = [
    "README.md",
    "RELEASE.md",
    "docs/rules.example.json",
    "docs/SHERPA-LICENSE.txt",
];
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn unix_seconds(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn zip_mtime(path: &Path) -> zip::DateTime {
    let secs = unix_seconds(path);
    let days = (secs / 86_400) as i64;
    let tod = (secs % 86_400) as u32;
    let hour = (tod / 3_600) as u8;
    let minute = ((tod % 3_600) / 60) as u8;
    let second = (tod % 60) as u8;
    // Howard Hinnant's civil-from-days conversion (UTC).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let year = (y + i64::from(month <= 2)).clamp(1980, 2107) as u16;
    zip::DateTime::from_date_and_time(year, month, day, hour, minute, second).unwrap_or_default()
}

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
    let mut executables = BINARIES.to_vec();
    if windows {
        executables.extend(WINDOWS_VULKAN_WORKERS);
    }
    for exe in &executables {
        let name = format!("{exe}{}", if windows { ".exe" } else { "" });
        let path = bin.join(&name);
        validate(&path, windows)?;
        files.push((name, path, 0o755));
    }
    // Exercise the OS loader before archiving. All workers reject a missing
    // argument before loading any weights or reading stdin.
    if windows == cfg!(windows) {
        for (_, path, _) in &files[1..executables.len()] {
            let output = std::process::Command::new(path).output()?;
            ensure!(
                !output.status.success()
                    && String::from_utf8_lossy(&output.stderr).contains("missing model"),
                "Cannot start {}. Check native runtime dependencies.",
                path.display()
            );
        }
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for doc in DOCS {
        files.push((doc.to_owned(), source.join(doc), 0o644));
    }
    if !windows {
        files.push(("docs/LINUX.md".into(), source.join("docs/LINUX.md"), 0o644));
        for name in ["koeji.desktop", "koeji-daemon.service"] {
            files.push((
                format!("packaging/{name}"),
                source.join("packaging/arch").join(name),
                0o644,
            ));
        }
        for (dest, src) in [
            ("packaging/koeji.png", "crates/ui/icon.png"),
            ("packaging/koeji.svg", "crates/ui/icon.svg"),
        ] {
            files.push((dest.into(), source.join(src), 0o644));
        }
    }
    fs::create_dir_all(dist)?;
    let output = dist.join(format!(
        "{prefix}.{}",
        if windows { "zip" } else { "tar.zst" }
    ));
    let mut tmp = tempfile::NamedTempFile::new_in(dist)?;
    if windows {
        let mut zip = ZipWriter::new(tmp.as_file_mut());
        for (name, path, _) in &files {
            // Preserve real timestamps so upgraded Windows binaries invalidate Explorer's icon cache.
            zip.start_file(
                name,
                SimpleFileOptions::default()
                    .compression_level(Some(9))
                    .last_modified_time(zip_mtime(path)),
            )?;
            io::copy(&mut File::open(path)?, &mut zip)?;
        }
        zip.finish()?;
        let mut archive = ZipArchive::new(tmp.reopen()?)?;
        ensure!(archive.len() == files.len(), "invalid ZIP contents");
        for (name, _, _) in &files {
            io::copy(&mut archive.by_name(name)?, &mut io::sink())?;
        }
    } else {
        let mut encoder = zstd::Encoder::new(tmp.as_file_mut(), 19)?;
        encoder.include_checksum(true)?;
        let mut tar = tar::Builder::new(encoder);
        for (name, path, mode) in &files {
            let file = File::open(path)?;
            let mut header = tar::Header::new_gnu();
            header.set_mode(*mode);
            header.set_size(file.metadata()?.len());
            header.set_mtime(unix_seconds(path));
            header.set_cksum();
            tar.append_data(&mut header, format!("{prefix}/{name}"), file)?;
        }
        tar.into_inner()?.finish()?.flush()?;
        let mut archive = tar::Archive::new(zstd::Decoder::new(tmp.reopen()?)?);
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
        // Read the end of the frame to verify its checksum after tar's end marker.
        io::copy(&mut archive.into_inner(), &mut io::sink())?;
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

#[test]
fn windows_bundle_requires_both_worker_variants() {
    let root = tempfile::tempdir().unwrap();
    let mut pe = [0; 64];
    pe[..2].copy_from_slice(b"MZ");
    pe[60] = 8;
    pe[8..14].copy_from_slice(b"PE\0\0\x64\x86");
    for exe in BINARIES {
        fs::write(root.path().join(format!("{exe}.exe")), pe).unwrap();
    }
    for worker in WINDOWS_VULKAN_WORKERS {
        let err = package("windows", root.path(), root.path()).unwrap_err();
        assert!(err.to_string().contains(&format!("{worker}.exe")));
        fs::write(root.path().join(format!("{worker}.exe")), pe).unwrap();
    }
    #[cfg(not(windows))]
    {
        // A stale Sherpa library from an earlier build must never enter the ZIP.
        fs::write(root.path().join("onnxruntime.dll"), pe).unwrap();
        let zip = package("windows", root.path(), root.path()).unwrap();
        let archive = ZipArchive::new(File::open(zip).unwrap()).unwrap();
        assert!(!archive.file_names().any(|name| name.ends_with(".dll")));
    }
}

#[test]
fn zip_mtime_uses_file_timestamp_instead_of_dos_epoch() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let mtime = zip_mtime(file.path());
    assert!(
        mtime.year() >= 2024,
        "unexpected ZIP year: {}",
        mtime.year()
    );
}
