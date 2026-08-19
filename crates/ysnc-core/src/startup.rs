use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{Error, Result};
#[allow(unused_imports)]
use crate::model::{ENFORCER_LABEL, WINDOWS_STARTUP_VALUE};
use crate::paths;

/// Sidecar file names Tauri may produce. It strips the target triple when it
/// bundles, but a locally built sidecar still carries it.
fn sibling_enforcer(dir: &Path) -> Option<PathBuf> {
    for name in ["ysnc-enforcer.exe", "ysnc-enforcer"] {
        let candidate = dir.join(name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    let entries = fs::read_dir(dir).ok()?;
    entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(|name| name.starts_with("ysnc-enforcer"))
                .unwrap_or(false)
                && path.is_file()
        })
}

pub fn current_enforcer_binary() -> Option<PathBuf> {
    if let Ok(path) = std::env::current_exe() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.contains("enforcer") {
            return Some(path);
        }
        if let Some(sidecar) = path.parent().and_then(sibling_enforcer) {
            return Some(sidecar);
        }
    }
    let candidates = [
        PathBuf::from("target/debug/ysnc-enforcer.exe"),
        PathBuf::from("target/release/ysnc-enforcer.exe"),
        PathBuf::from("target/debug/ysnc-enforcer"),
        PathBuf::from("target/release/ysnc-enforcer"),
        PathBuf::from("../target/debug/ysnc-enforcer.exe"),
        PathBuf::from("../target/release/ysnc-enforcer.exe"),
        PathBuf::from("../../target/debug/ysnc-enforcer.exe"),
        PathBuf::from("../../target/release/ysnc-enforcer.exe"),
        PathBuf::from("../../target/debug/ysnc-enforcer"),
        PathBuf::from("../../target/release/ysnc-enforcer"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

pub fn install_enforcer() -> Result<PathBuf> {
    let dest = paths::enforcer_install_path()?;
    let src = current_enforcer_binary().ok_or_else(|| {
        Error::msg(
            "Could not find ysnc-enforcer binary. Build it with `cargo build -p ysnc-enforcer`.",
        )
    })?;
    if src != dest {
        fs::copy(&src, &dest)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&dest)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&dest, perms)?;
        }
    }
    install_login_item(&dest)?;
    Ok(dest)
}

pub fn spawn_enforcer() -> Result<()> {
    if enforcer_running() {
        return Ok(());
    }
    let path = {
        let installed = paths::enforcer_install_path()?;
        if installed.exists() {
            installed
        } else {
            current_enforcer_binary().ok_or_else(|| {
                Error::msg("Enforcer binary is not installed. Build ysnc-enforcer first.")
            })?
        }
    };
    Command::new(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::msg(format!("failed to start enforcer: {e}")))?;
    Ok(())
}

/// Executables that belong to this app, for the enforcer's self-exemption.
pub fn own_process_paths(desktop_exe: Option<&str>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            if let Some(sidecar) = sibling_enforcer(dir) {
                paths.push(sidecar);
            }
        }
        paths.push(current);
    }
    if let Ok(installed) = paths::enforcer_install_path() {
        paths.push(installed);
    }
    if let Some(desktop) = desktop_exe.filter(|value| !value.trim().is_empty()) {
        paths.push(PathBuf::from(desktop));
    }
    paths
}

pub fn enforcer_running() -> bool {
    is_process_running("ysnc-enforcer")
}

fn is_process_running(needle: &str) -> bool {
    #[cfg(windows)]
    {
        let output = Command::new("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {needle}.exe"), "/NH"])
            .output();
        if let Ok(output) = output {
            let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
            return text.contains(&format!("{needle}.exe"));
        }
        false
    }
    #[cfg(not(windows))]
    {
        let output = Command::new("pgrep").args(["-f", needle]).output();
        matches!(output, Ok(o) if !o.stdout.is_empty())
    }
}

pub fn uninstall_login_item() -> Result<()> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_SET_VALUE,
        ) {
            let _ = key.delete_value(WINDOWS_STARTUP_VALUE);
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let plist = paths::launch_agent_path()?;
        if plist.exists() {
            let _ = Command::new("launchctl")
                .args(["unload", plist.to_str().unwrap_or_default()])
                .status();
            fs::remove_file(plist)?;
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = WINDOWS_STARTUP_VALUE;
        let _ = ENFORCER_LABEL;
        Ok(())
    }
}

fn install_login_item(enforcer: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
        // Quoted: an unquoted path with spaces (Program Files) is parsed as
        // several arguments at logon and the enforcer never starts.
        let path = format!("\"{}\"", enforcer.display());
        key.set_value(WINDOWS_STARTUP_VALUE, &path)?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let plist_path = paths::launch_agent_path()?;
        if let Some(parent) = plist_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let program = enforcer.display();
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{ENFORCER_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{program}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
</dict>
</plist>
"#
        );
        fs::write(&plist_path, plist)?;
        let _ = Command::new("launchctl")
            .args(["unload", plist_path.to_str().unwrap_or_default()])
            .status();
        let status = Command::new("launchctl")
            .args(["load", plist_path.to_str().unwrap_or_default()])
            .status()?;
        if !status.success() {
            return Err(Error::msg("launchctl load failed"));
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = enforcer;
        let _ = ENFORCER_LABEL;
        Ok(())
    }
}
