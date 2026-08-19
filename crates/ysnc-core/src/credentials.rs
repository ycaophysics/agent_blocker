use keyring::Entry;
use rand::RngCore;

use crate::error::Result;
use crate::paths;

const SERVICE: &str = "YouShallNotCode";

/// An explicit data directory means a self-contained install (tests, portable
/// copies, development). Secrets then stay inside that directory instead of
/// being written into the machine's real keychain.
fn use_keychain() -> bool {
    std::env::var_os("YSNC_DATA_DIR").is_none()
}

fn entry(name: &str) -> Option<Entry> {
    if !use_keychain() {
        return None;
    }
    Entry::new(SERVICE, name).ok()
}

pub const SENDBLUE_KEY_ID: &str = "sendblue-api-key-id";
pub const SENDBLUE_SECRET: &str = "sendblue-api-secret-key";
pub const INTEGRITY_KEY: &str = "integrity-key";
pub const OVERRIDE_SIGNING_SECRET: &str = "override-signing-secret";
pub const BACKEND_CLIENT_TOKEN: &str = "backend-client-token";

pub const ALL_SECRETS: &[&str] = &[
    SENDBLUE_KEY_ID,
    SENDBLUE_SECRET,
    INTEGRITY_KEY,
    OVERRIDE_SIGNING_SECRET,
    BACKEND_CLIENT_TOKEN,
];

/// Where a secret actually ended up. The UI reports this instead of claiming
/// everything is in the OS keychain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretStore {
    Keychain,
    DataDirFile,
    Missing,
}

pub fn set_secret(name: &str, value: &str) -> Result<()> {
    if let Some(entry) = entry(name) {
        if entry.set_password(value).is_ok() {
            // A previous fallback copy would otherwise linger in plain text.
            let _ = remove_fallback(name);
            return Ok(());
        }
    }
    write_fallback(name, value)
}

pub fn storage_of(name: &str) -> SecretStore {
    if let Some(entry) = entry(name) {
        if entry.get_password().is_ok() {
            return SecretStore::Keychain;
        }
    }
    match fallback_path(name) {
        Ok(path) if path.exists() => SecretStore::DataDirFile,
        _ => SecretStore::Missing,
    }
}

/// True when any secret lives in the data folder rather than the OS keychain,
/// either because this is a self-contained install or because no keychain was
/// available.
pub fn uses_plaintext_fallback() -> bool {
    if !use_keychain() {
        return true;
    }
    ALL_SECRETS
        .iter()
        .any(|name| storage_of(name) == SecretStore::DataDirFile)
}

pub fn get_secret(name: &str) -> Result<Option<String>> {
    match entry(name) {
        Some(entry) => match entry.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(_) => read_fallback(name),
        },
        None => read_fallback(name),
    }
}

pub fn has_secret(name: &str) -> bool {
    matches!(get_secret(name), Ok(Some(value)) if !value.trim().is_empty())
}

pub fn delete_secret(name: &str) -> Result<()> {
    if let Some(entry) = entry(name) {
        let _ = entry.delete_credential();
    }
    let path = fallback_path(name)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

pub fn load_or_create_integrity_key() -> Result<Vec<u8>> {
    if let Some(existing) = get_secret(INTEGRITY_KEY)? {
        if let Ok(bytes) = hex::decode(existing.trim()) {
            if bytes.len() == 32 {
                return Ok(bytes);
            }
        }
    }
    let mut key = vec![0u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    set_secret(INTEGRITY_KEY, &hex::encode(&key))?;
    Ok(key)
}

fn fallback_path(name: &str) -> Result<std::path::PathBuf> {
    Ok(paths::data_dir()?.join(format!(".{name}")))
}

fn remove_fallback(name: &str) -> Result<()> {
    let path = fallback_path(name)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn write_fallback(name: &str, value: &str) -> Result<()> {
    let path = fallback_path(name)?;
    std::fs::write(&path, value)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path)?.permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&path, perms)?;
    }
    Ok(())
}

fn read_fallback(name: &str) -> Result<Option<String>> {
    let path = fallback_path(name)?;
    if !path.exists() {
        return Ok(None);
    }
    Ok(Some(std::fs::read_to_string(path)?))
}
