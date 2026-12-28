//! Shared by setup and the speech worker. Match the generated Sherpa C bindings.
//! Only the CPU C API and its ONNX dependencies are needed for Parakeet.
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

pub const DIR: &str = "parakeet-runtime-2.0.4";

#[cfg(target_os = "linux")]
pub const ARCHIVE: (&str, &str) = (
    "sherpa-onnx-v2.0.4-linux-x64-shared-no-tts-lib",
    "dcf27991f0c4becbc631087df6bb7459ebd9a87cbf7d92d5fbd4c77a7ba61293",
);
#[cfg(windows)]
pub const ARCHIVE: (&str, &str) = (
    "sherpa-onnx-v2.0.4-win-x64-shared-MD-Release-no-tts-lib",
    "ef80beb418fa56d12c5863397848de3b3dd4fac1e61b7f8dc682174f1ea30ae4",
);

#[cfg(target_os = "linux")]
pub const API: &str = "libsherpa-onnx-c-api.so";
#[cfg(windows)]
pub const API: &str = "sherpa-onnx-c-api.dll";

#[cfg(target_os = "linux")]
pub const FILES: &[(&str, &str)] = &[
    (
        "libonnxruntime.so",
        "4b3607aebd1784b26b6f9b20e4bd974c7ab8287043e4d095cb7d2cb40b5e566e",
    ),
    (
        API,
        "a01f09f095921f3c920d4ab9034d91a8517970741eac6e818fbb8385ce921a3f",
    ),
];
#[cfg(windows)]
pub const FILES: &[(&str, &str)] = &[
    (
        "onnxruntime.dll",
        "422d776ab0e3218260f7f628fcb84606aaa5c21116f720c8619a6da5e0b2e0f9",
    ),
    (
        "onnxruntime_providers_shared.dll",
        "0190137dee4933261c065c5d030c3568a68c7aa43cad942b4726a07011738bc2",
    ),
    (
        API,
        "ea2b0a61d57160b737360d27431921c5b306beb42215684ffe4494c9aee07e72",
    ),
];

pub fn valid_directory(dir: &Path) -> bool {
    dir.symlink_metadata().is_ok_and(|m| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if m.permissions().mode() & 0o022 != 0 {
                return false;
            }
        }
        m.is_dir()
    })
}

pub fn present(dir: &Path) -> bool {
    valid_directory(dir)
        && FILES
            .iter()
            .all(|(name, _)| dir.join(name).symlink_metadata().is_ok_and(|m| m.is_file()))
}

pub fn verified(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1024 * 1024];
    loop {
        match file.read(&mut buf) {
            Ok(0) => return hex::encode(hash.finalize()) == expected,
            Ok(n) => hash.update(&buf[..n]),
            Err(_) => return false,
        }
    }
}

pub fn ready(dir: &Path) -> bool {
    present(dir)
        && FILES
            .iter()
            .all(|(name, hash)| verified(&dir.join(name), hash))
}
