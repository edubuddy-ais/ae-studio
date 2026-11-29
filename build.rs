fn main() {
    println!("cargo:rerun-if-changed=src/desktop_assets/drz.res");
    println!("cargo:rerun-if-changed=src/desktop_assets/drz-icon.o");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var_os("CARGO_FEATURE_DESKTOP").is_none()
    {
        return;
    }
    let resource = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        "drz.res"
    } else {
        "drz-icon.o"
    };
    let path = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("src/desktop_assets").join(resource);
    for binary in ["AeStudio", "ae-studio"] {
        println!("cargo:rustc-link-arg-bin={binary}={}", path.display());
    }
}
