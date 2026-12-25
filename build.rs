// Ties bar.exe to the package in package\AppxManifest.xml. Without that registration the app still runs, only without live alerts.
fn main() {
    println!("cargo:rerun-if-changed=package/bar.manifest");
    let m = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("package/bar.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", m.display());
}
