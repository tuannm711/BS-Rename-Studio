//! Embeds the icon and version information in the exe.
//!
//! Only for MSVC builds (CI and releases): the windows-gnu setup used on
//! development machines ships no `windres`, and the app works without it.

fn main() {
    println!("cargo:rerun-if-changed=../srs-app/assets/app.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../srs-app/assets/app.ico");
        res.set("ProductName", "Smart Rename Studio");
        res.set("FileDescription", "Smart Rename Studio (command line)");
        res.set("OriginalFilename", "srs.exe");
        res.compile().expect("embedding the Windows resources failed");
    }
}
