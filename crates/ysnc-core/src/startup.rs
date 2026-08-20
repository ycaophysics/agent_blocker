use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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

/// A freshly spawned enforcer needs a moment before its first heartbeat. Without
/// this, every UI poll would start another one.
static LAST_SPAWN: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
const SPAWN_COOLDOWN: Duration = Duration::from_secs(15);

pub fn spawn_enforcer() -> Result<()> {
    if enforcer_running() {
        return Ok(());
    }
    {
        let mut last = LAST_SPAWN.lock().unwrap_or_else(|err| err.into_inner());
        if let Some(previous) = *last {
            if previous.elapsed() < SPAWN_COOLDOWN {
                return Ok(());
            }
        }
        *last = Some(Instant::now());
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
    let mut command = Command::new(&path);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: never flash a console at the user.
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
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

/// The enforcer refreshes this while it runs. Asking the operating system
/// instead meant shelling out to `tasklist`, which pops a console window on
/// Windows every single time — several times a second, once the UI started
/// polling.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Heartbeat {
    pid: u32,
    at: String,
}

const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(2);
const HEARTBEAT_STALE_AFTER: chrono::TimeDelta = chrono::TimeDelta::seconds(10);

/// Called by the enforcer on every tick; writes at most once per interval.
pub fn touch_heartbeat(last: &mut Option<Instant>) -> Result<()> {
    if let Some(previous) = last {
        if previous.elapsed() < HEARTBEAT_INTERVAL {
            return Ok(());
        }
    }
    let beat = Heartbeat {
        pid: std::process::id(),
        at: chrono::Utc::now().to_rfc3339(),
    };
    paths::write_atomic(&paths::heartbeat_path()?, &serde_json::to_vec(&beat)?)?;
    *last = Some(Instant::now());
    Ok(())
}

pub fn enforcer_running() -> bool {
    let Ok(path) = paths::heartbeat_path() else {
        return false;
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(beat) = serde_json::from_str::<Heartbeat>(&raw) else {
        return false;
    };
    let Ok(at) = chrono::DateTime::parse_from_rfc3339(&beat.at) else {
        return false;
    };
    chrono::Utc::now().signed_duration_since(at.to_utc()) < HEARTBEAT_STALE_AFTER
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

/// Whether launchd already knows the job. `launchctl list <label>` exits
/// non-zero when it does not, which is cheaper and quieter than reloading.
#[cfg(target_os = "macos")]
fn login_item_registered() -> bool {
    Command::new("launchctl")
        .args(["list", ENFORCER_LABEL])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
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
        // The enforcer reinstalls itself on every start, so this used to rewrite
        // the plist and bounce launchd several times a session. macOS announces
        // each of those as "Background Items Added", and the unload killed the
        // very process doing the installing. Touch launchd only when the file
        // actually changed or the job is not registered.
        let unchanged = fs::read_to_string(&plist_path)
            .map(|existing| existing == plist)
            .unwrap_or(false);
        if unchanged && login_item_registered() {
            return Ok(());
        }
        fs::write(&plist_path, plist)?;
        if login_item_registered() {
            let _ = Command::new("launchctl")
                .args(["unload", plist_path.to_str().unwrap_or_default()])
                .status();
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TestEnv;

    #[test]
    fn the_heartbeat_decides_whether_the_enforcer_is_running() {
        let _env = TestEnv::new();
        assert!(!enforcer_running(), "no heartbeat means not running");

        let mut last = None;
        touch_heartbeat(&mut last).unwrap();
        assert!(enforcer_running());
        assert!(last.is_some());

        // Writes are rate limited, so a second call inside the interval is a
        // no-op rather than another file write.
        let before = std::fs::read_to_string(paths::heartbeat_path().unwrap()).unwrap();
        touch_heartbeat(&mut last).unwrap();
        assert_eq!(
            before,
            std::fs::read_to_string(paths::heartbeat_path().unwrap()).unwrap()
        );
    }

    #[test]
    fn a_stale_heartbeat_reads_as_stopped() {
        let _env = TestEnv::new();
        let stale = serde_json::json!({
            "pid": 1,
            "at": (chrono::Utc::now() - chrono::TimeDelta::minutes(5)).to_rfc3339(),
        });
        std::fs::write(
            paths::heartbeat_path().unwrap(),
            serde_json::to_vec(&stale).unwrap(),
        )
        .unwrap();
        assert!(!enforcer_running(), "a killed enforcer must not look alive");
    }

    #[test]
    fn checking_for_the_enforcer_never_launches_a_process() {
        // Regression: this used to shell out to `tasklist`, which pops a console
        // window on Windows every time the UI polled.
        let source = include_str!("startup.rs");
        let checker = source
            .split("pub fn enforcer_running")
            .nth(1)
            .expect("function present");
        let body = checker
            .split(
                "
}",
            )
            .next()
            .unwrap();
        assert!(
            !body.contains("Command::new"),
            "enforcer_running must not spawn a process"
        );
    }
}
