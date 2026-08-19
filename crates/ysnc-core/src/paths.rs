use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Result;

/// Write via a temporary file and rename, so a reader never sees half a file and
/// mistakes it for tampering.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    // The desktop and the enforcer both write these files, so the temporary name
    // is per-process: sharing one would let two partial writes interleave and
    // produce a file that reads as tampered.
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("ysnc");
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

pub fn data_dir() -> Result<PathBuf> {
    if let Some(override_dir) = std::env::var_os("YSNC_DATA_DIR") {
        let dir = PathBuf::from(override_dir);
        fs::create_dir_all(&dir)?;
        fs::create_dir_all(dir.join("evidence"))?;
        return Ok(dir);
    }
    let base = if cfg!(target_os = "macos") {
        dirs_fallback_home()?.join("Library/Application Support")
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| crate::error::Error::Paths("APPDATA is not set".into()))?
    } else {
        dirs_fallback_home()?.join(".local/share")
    };
    let dir = base.join("YouShallNotCode");
    fs::create_dir_all(&dir)?;
    fs::create_dir_all(dir.join("evidence"))?;
    Ok(dir)
}

pub fn db_path() -> Result<PathBuf> {
    Ok(data_dir()?.join("ysnc.db"))
}

pub fn lock_path() -> Result<PathBuf> {
    Ok(data_dir()?.join("lock.json"))
}

pub fn tamper_path() -> Result<PathBuf> {
    Ok(data_dir()?.join("tamper.json"))
}

pub fn heartbeat_path() -> Result<PathBuf> {
    Ok(data_dir()?.join("heartbeat.json"))
}

pub fn enforcer_install_path() -> Result<PathBuf> {
    let exe_name = if cfg!(windows) {
        "ysnc-enforcer.exe"
    } else {
        "ysnc-enforcer"
    };
    Ok(data_dir()?.join(exe_name))
}

pub fn launch_agent_path() -> Result<PathBuf> {
    Ok(dirs_fallback_home()?.join("Library/LaunchAgents/com.youshallnotcode.enforcer.plist"))
}

fn dirs_fallback_home() -> Result<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        return Ok(PathBuf::from(home));
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return Ok(PathBuf::from(profile));
    }
    Err(crate::error::Error::Paths("HOME is not set".into()))
}

#[cfg(test)]
pub fn data_dir_override() -> Option<PathBuf> {
    std::env::var_os("YSNC_DATA_DIR").map(PathBuf::from)
}
