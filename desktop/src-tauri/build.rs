use std::path::Path;

fn main() {
    // The enforcer ships inside the bundle as a sidecar. Tauri fails the build
    // when it is missing, which is deliberate — an installer without it would
    // enforce nothing — but the raw error does not say how to fix it.
    let target = std::env::var("TARGET").unwrap_or_default();
    let suffix = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    let sidecar = Path::new("binaries").join(format!("ysnc-enforcer-{target}{suffix}"));
    if !sidecar.exists() {
        println!(
            "cargo:warning=missing sidecar {}. Run `npm run sidecar` in desktop/ (or `node \
             desktop/scripts/build-sidecar.mjs`) to build and stage the enforcer.",
            sidecar.display()
        );
    }
    println!("cargo:rerun-if-changed=binaries");

    tauri_build::build()
}
