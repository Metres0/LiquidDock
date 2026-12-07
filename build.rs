fn main() {
    println!("cargo:rerun-if-changed=assets/liquiddock.ico");
    println!("cargo:rerun-if-changed=assets/LiquidDock.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/liquiddock.ico");
    res.set_manifest_file("assets/LiquidDock.manifest");
    res.set("ProductName", "LiquidDock");
    res.set("FileDescription", "LiquidDock - liquid glass dock for Windows");
    res.set("CompanyName", "LiquidDock");
    res.set("LegalCopyright", "MIT licensed");
    res.set("OriginalFilename", "LiquidDock.exe");
    if let Err(err) = res.compile() {
        println!("cargo:warning=icon embedding skipped: {err}");
    }
}
