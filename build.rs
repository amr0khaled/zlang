fn main() {
    println!("cargo::rustc-check-cfg=cfg(is_release)");
    println!("cargo::rerun-if-changed=build.rs");

    if std::env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo::rustc-cfg=is_release");
    }
}
