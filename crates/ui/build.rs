fn main() {
    for path in ["web", "build.mjs", "package.json", "package-lock.json"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let status = std::process::Command::new("node")
        .arg("build.mjs")
        .status()
        .expect("Install Node.js to build the React dashboard");
    assert!(
        status.success(),
        "Run npm ci --prefix crates/ui before building"
    );

    // The native recording pill already links a Windows application manifest.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest()),
    )
    .unwrap();
}
