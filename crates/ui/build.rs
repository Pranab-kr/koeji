fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=icon.ico");
        // GPUI loads resource ID 1 for its Windows window class.
        winresource::WindowsResource::new()
            .set_icon("icon.ico")
            .set("ProductName", "Koeji")
            .set("FileDescription", "Koeji")
            .compile_for("koeji")
            .expect("embed Koeji Windows icon");
    }
}
