//! Embeds the application icon and version information into the executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("FileDescription", "文件夹占用查找器");
    res.set("ProductName", "文件夹占用查找器");
    res.set("FileVersion", "0.1.3");
    res.set("ProductVersion", "0.1.3");
    res.set("LegalCopyright", "");
    res.compile()
        .expect("failed to embed the Windows resources");
}
