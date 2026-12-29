// Gives gumdrop.exe its icon, and ties it to the package in package\AppxManifest.xml. Without that registration the app still runs, only without live alerts.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    embed_resource::compile("assets/icon/icon.rc", embed_resource::NONE).manifest_required().unwrap();
    println!("cargo:rerun-if-changed=package/gumdrop.manifest");
    // Not every edition of Windows has these two, and the bar has to start there too. They are only loaded for a recording.
    println!("cargo:rustc-link-lib=delayimp");
    for part in ["mfplat", "mfreadwrite"] { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{part}.dll"); }
    let m = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("package/gumdrop.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", m.display());
}
