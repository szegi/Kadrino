//! Adds the icon to the .exe file. Without the system tools the program still builds, only without an icon.
fn main() {
    println!("cargo:rerun-if-changed=package/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::path::Path::new("package/icon.ico").exists()
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("package/icon.ico");
        r.set("ProductName", "Kadrino");
        r.set("FileDescription", "Kadrino, comic editor");
        if let Err(e) = r.compile() {
            println!("cargo:warning=Icon skipped: {e}");
        }
    }
}
