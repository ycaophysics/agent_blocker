use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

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

/// macOS authorizes keychain reads per binary, and neither binary carries a
/// developer signature, so *every* read can raise a password dialog. The UI
/// polls three commands every four seconds, each one opens a `Store` (which
/// reads the integrity key) and `app_settings` probes five more secrets — read
/// straight through, that is a dialog every few seconds from two processes at
/// once. So a secret is read once per process and reused. Writers bump a
/// revision file in the data directory, which lets the other process notice a
/// rewrite without touching the keychain to find out.
#[derive(Clone)]
struct Cached {
    value: Option<String>,
    store: SecretStore,
}

struct CacheState {
    scope: String,
    revision: u64,
    entries: HashMap<String, Cached>,
    /// A refused read is remembered too. Without this the enforcer, which
    /// retries opening its store every 750ms, re-asks the keychain every 750ms
    /// — the user cannot dismiss a dialog that reappears faster than they can
    /// click it.
    failures: HashMap<String, (Instant, String)>,
}

/// How long a refused keychain read stands before it is worth asking again.
const REFUSAL_COOLDOWN: Duration = Duration::from_secs(60);

fn cache() -> &'static Mutex<CacheState> {
    static CACHE: OnceLock<Mutex<CacheState>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(CacheState {
            scope: String::new(),
            revision: 0,
            entries: HashMap::new(),
            failures: HashMap::new(),
        })
    })
}

/// Secrets belong to a data directory: a self-contained install keeps them in
/// files there, and tests point `YSNC_DATA_DIR` at a fresh directory per case.
/// Caching across those would hand one install another's secrets.
fn scope() -> String {
    match std::env::var_os("YSNC_DATA_DIR") {
        Some(dir) => dir.to_string_lossy().into_owned(),
        None => "keychain".to_string(),
    }
}

fn revision_path() -> Result<std::path::PathBuf> {
    Ok(paths::data_dir()?.join(".secrets-revision"))
}

fn revision() -> u64 {
    revision_path()
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

fn bump_revision() {
    if let Ok(path) = revision_path() {
        let _ = std::fs::write(path, revision().wrapping_add(1).to_string());
    }
}

fn lock_cache() -> std::sync::MutexGuard<'static, CacheState> {
    cache().lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn cached(name: &str) -> Result<Cached> {
    let scope_now = scope();
    let revision_now = revision();
    {
        let mut state = lock_cache();
        if state.scope != scope_now || state.revision != revision_now {
            state.entries.clear();
            state.failures.clear();
            state.scope = scope_now.clone();
            state.revision = revision_now;
        } else if let Some(hit) = state.entries.get(name) {
            return Ok(hit.clone());
        }
        if let Some((refused_at, message)) = state.failures.get(name) {
            if refused_at.elapsed() < REFUSAL_COOLDOWN {
                return Err(crate::error::Error::msg(message.clone()));
            }
        }
    }
    let fresh = match read_secret(name) {
        Ok(value) => value,
        Err(err) => {
            let message = err.to_string();
            lock_cache()
                .failures
                .insert(name.to_string(), (Instant::now(), message.clone()));
            return Err(crate::error::Error::msg(message));
        }
    };
    let mut state = lock_cache();
    if state.scope == scope_now && state.revision == revision_now {
        state.failures.remove(name);
        state.entries.insert(name.to_string(), fresh.clone());
    }
    Ok(fresh)
}

fn remember(name: &str, value: Cached) {
    let mut state = lock_cache();
    state.scope = scope();
    state.revision = revision();
    state.failures.remove(name);
    state.entries.insert(name.to_string(), value);
}

fn read_secret(name: &str) -> Result<Cached> {
    if let Some(entry) = entry(name) {
        match entry.get_password() {
            Ok(value) => {
                return Ok(Cached {
                    value: Some(value),
                    store: SecretStore::Keychain,
                })
            }
            // Nothing stored yet — a first run, or a secret this install never set.
            Err(keyring::Error::NoEntry) => {}
            // The keychain holds the secret but would not hand it over: a denied
            // prompt, a locked keychain, a rebuilt binary the ACL no longer
            // recognizes. Treating that as "absent" is what let
            // `load_or_create_integrity_key` mint a *second* integrity key, which
            // made the existing lock file fail its HMAC and framed the user for
            // tampering with a database that held no commitments at all. Refuse
            // loudly instead.
            Err(err) => {
                return Err(crate::error::Error::msg(format!(
                    "could not read {name} from the login keychain: {err}"
                )))
            }
        }
    }
    Ok(match read_fallback(name)? {
        Some(value) => Cached {
            value: Some(value),
            store: SecretStore::DataDirFile,
        },
        None => Cached {
            value: None,
            store: SecretStore::Missing,
        },
    })
}

pub fn set_secret(name: &str, value: &str) -> Result<()> {
    if let Some(entry) = entry(name) {
        if entry.set_password(value).is_ok() {
            // A previous fallback copy would otherwise linger in plain text.
            let _ = remove_fallback(name);
            bump_revision();
            remember(
                name,
                Cached {
                    value: Some(value.to_string()),
                    store: SecretStore::Keychain,
                },
            );
            return Ok(());
        }
    }
    write_fallback(name, value)?;
    bump_revision();
    remember(
        name,
        Cached {
            value: Some(value.to_string()),
            store: SecretStore::DataDirFile,
        },
    );
    Ok(())
}

pub fn storage_of(name: &str) -> SecretStore {
    cached(name).map(|hit| hit.store).unwrap_or(SecretStore::Missing)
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
    Ok(cached(name)?.value)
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
    bump_revision();
    remember(
        name,
        Cached {
            value: None,
            store: SecretStore::Missing,
        },
    );
    Ok(())
}

/// The key every lock file, tamper record and commitment signature is bound to.
/// A new one silently invalidates all of them, so this only ever creates a key
/// when the store is genuinely empty; an unreadable keychain propagates as an
/// error from `get_secret` and never reaches the creation path below.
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
