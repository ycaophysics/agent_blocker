//! Packaging guards.
//!
//! The 0.1 installer shipped `desktop.exe` alone: the app claimed LOCKED while
//! nothing enforced it. These tests fail if the enforcer stops being part of the
//! bundle.

use std::path::PathBuf;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn config() -> serde_json::Value {
    let raw = std::fs::read_to_string(manifest_dir().join("tauri.conf.json"))
        .expect("tauri.conf.json is readable");
    serde_json::from_str(&raw).expect("tauri.conf.json is valid JSON")
}

#[test]
fn the_bundle_identifier_does_not_end_with_app() {
    let config = config();
    let identifier = config["identifier"]
        .as_str()
        .expect("identifier is a string");
    assert!(
        !identifier.ends_with(".app"),
        "macOS cannot bundle an identifier that ends with .app (it collides with the app bundle extension), found {identifier}"
    );
}

#[test]
fn the_enforcer_is_declared_as_a_bundled_sidecar() {
    let config = config();
    let external = config["bundle"]["externalBin"]
        .as_array()
        .expect("bundle.externalBin must list the enforcer");
    assert!(
        external
            .iter()
            .filter_map(|value| value.as_str())
            .any(|value| value.ends_with("ysnc-enforcer")),
        "bundle.externalBin must contain binaries/ysnc-enforcer, found {external:?}"
    );
}

#[test]
fn the_build_command_stages_the_sidecar() {
    let config = config();
    let before_build = config["build"]["beforeBuildCommand"]
        .as_str()
        .unwrap_or_default();
    let package_json = std::fs::read_to_string(manifest_dir().join("../package.json"))
        .expect("desktop/package.json is readable");
    let package: serde_json::Value =
        serde_json::from_str(&package_json).expect("package.json is valid JSON");
    let script_name = before_build.trim_start_matches("npm run ").trim();
    let script = package["scripts"][script_name].as_str().unwrap_or_else(|| {
        panic!("beforeBuildCommand runs `{before_build}`, which is not a script")
    });
    assert!(
        script.contains("sidecar"),
        "the build script must stage the enforcer sidecar, found `{script}`"
    );
    let sidecar_script = std::fs::read_to_string(manifest_dir().join("../scripts/build-sidecar.mjs"))
        .expect("the sidecar build script is missing");
    assert!(
        sidecar_script.contains("x86_64-apple-darwin")
            && sidecar_script.contains("aarch64-apple-darwin")
            && sidecar_script.contains("universal-apple-darwin"),
        "universal macOS staging must keep per-arch sidecar names; tauri-build looks those up while compiling each arch"
    );
}

#[test]
fn the_ui_opens_the_store_through_one_cached_slot() {
    let source = std::fs::read_to_string(manifest_dir().join("src/lib.rs"))
        .expect("desktop lib.rs is readable");
    let opens = source.matches("Store::open()").count();
    assert_eq!(
        opens, 1,
        "Store::open reads the integrity key; extra calls belong on the poll path and re-prompt the keychain, found {opens}"
    );
    assert!(
        source.contains("store_slot"),
        "UI commands must reuse one Store so polling does not re-read the keychain"
    );
}

/// Only meaningful after a build. Skipped when nothing has been staged yet so a
/// clean checkout still passes.
#[test]
fn a_staged_sidecar_is_named_the_way_tauri_expects() {
    let dir = manifest_dir().join("binaries");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let files: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    if files.is_empty() {
        return;
    }
    assert!(
        files
            .iter()
            .any(|name| name.starts_with("ysnc-enforcer-") && name.len() > "ysnc-enforcer-".len()),
        "staged sidecars must carry a target triple suffix, found {files:?}"
    );
}
