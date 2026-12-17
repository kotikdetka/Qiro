//! On Windows, embeds Qiro's icon (`assets/icons/Qiro.ico`) as resource 1,
//! which the mini app window shows in its title and the taskbar.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/Qiro.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    #[cfg(windows)]
    {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        let out = std::env::var("OUT_DIR").unwrap_or_default();
        let icon = std::path::Path::new(&manifest).join("../../assets/icons/Qiro.ico");
        let icon = icon.to_string_lossy().replace('\\', "/");
        let rc = std::path::Path::new(&out).join("qiro-webview.rc");
        if std::fs::write(&rc, format!("1 ICON \"{icon}\"\n")).is_ok() {
            let _ = embed_resource::compile(&rc, embed_resource::NONE);
        }
    }
}
