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
fn data_dir_override() -> bool {
    std::env::var_os("YSNC_DATA_DIR").is_some()
}

fn entry(name: &str) -> Option<Entry> {
    if data_dir_override() {
        return None;
    }
    Entry::new(SERVICE, name).ok()
}

/// Developer ID / Apple Development signatures keep a stable Team ID, so macOS
/// remembers "Always Allow". Ad-hoc and unsigned binaries get a new identity
/// on every rebuild, which is why the login-keychain dialog storms.
fn stably_signed() -> bool {
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
    #[cfg(target_os = "macos")]
    {
        static SIGNED: OnceLock<bool> = OnceLock::new();
        *SIGNED.get_or_init(|| {
            let Ok(exe) = std::env::current_exe() else {
                return false;
            };
            macos_binary_is_stably_signed(&exe)
        })
    }
}

#[cfg(target_os = "macos")]
fn macos_binary_is_stably_signed(path: &std::path::Path) -> bool {
    let output = std::process::Command::new("codesign")
        .args(["-dv", "--verbose=4"])
        .arg(path)
        .output();
    let Ok(output) = output else {
        return false;
    };
    // `codesign -dv` writes the diagnostic dump to stderr.
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    signature_is_stable(&text)
}

/// Whether `codesign -dv` output describes a signature macOS will keep in a
/// keychain ACL across launches.
#[cfg(any(test, target_os = "macos"))]
fn signature_is_stable(codesign_dv_text: &str) -> bool {
    if codesign_dv_text.contains("not signed at all") {
        return false;
    }
    if codesign_dv_text.contains("(adhoc)") || codesign_dv_text.contains("Signature=adhoc") {
        return false;
    }
    codesign_dv_text.lines().any(|line| {
        let line = line.trim();
        line.starts_with("TeamIdentifier=")
            && !line.contains("not set")
            && !line.contains("adhoc")
            && line.len() > "TeamIdentifier=".len()
    })
}

/// Create or update a keychain item only when the binary has a stable
/// identity. Unsigned macOS builds would otherwise mint items that prompt on
/// every subsequent read.
fn write_keychain() -> bool {
    !data_dir_override() && stably_signed()
}

/// Read the keychain when this is a signed install, or when an unsigned
/// install has not yet mirrored this secret to a file. A stray fallback file
/// without a mirror marker is *not* enough to skip the keychain: that file is
/// how a denied prompt once minted a second integrity key.
fn should_query_keychain(name: &str) -> bool {
    if data_dir_override() {
        return false;
    }
    if stably_signed() {
        return true;
    }
    !has_mirror(name)
}

fn has_mirror(name: &str) -> bool {
    let Ok(marker) = mirror_path(name) else {
        return false;
    };
    let Ok(fallback) = fallback_path(name) else {
        return false;
    };
    marker.exists() && fallback.exists()
}

fn mirror_path(name: &str) -> Result<std::path::PathBuf> {
    Ok(paths::data_dir()?.join(format!(".{name}.mirrored")))
}

fn write_mirror_marker(name: &str) -> Result<()> {
    let path = mirror_path(name)?;
    std::fs::write(&path, b"1")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path)?.permissions();
        perms.set_mode(0o600);
        std::fs::set_permissions(&path, perms)?;
    }
    Ok(())
}

fn remove_mirror_marker(name: &str) -> Result<()> {
    let path = mirror_path(name)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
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

/// macOS authorizes keychain reads per binary, and an unsigned binary can raise
/// a password dialog on *every* read. The UI polls three commands every two to
/// four seconds, each one opens a `Store` (which reads the integrity key) and
/// `app_settings` probes more secrets — read straight through, that is a dialog
/// every few seconds from two processes at once.
///
/// So a secret is read once per process and reused. Writers bump a revision
/// file in the data directory, which lets the other process notice a rewrite
/// without touching the keychain to find out. Cache misses share one in-flight
/// backend call, so overlapping Tauri commands cannot stack dialogs.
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

/// Serializes cache-miss I/O so concurrent `Store::open` / `app_settings`
/// calls share one keychain prompt instead of stacking one per Tauri worker.
fn io_lock() -> std::sync::MutexGuard<'static, ()> {
    static IO: OnceLock<Mutex<()>> = OnceLock::new();
    IO.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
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

fn reconcile(state: &mut CacheState, scope_now: &str, revision_now: u64) {
    if state.scope != scope_now || state.revision != revision_now {
        state.entries.clear();
        state.failures.clear();
        state.scope = scope_now.to_string();
        state.revision = revision_now;
    }
}

fn lookup_cached(name: &str) -> Option<std::result::Result<Cached, crate::error::Error>> {
    let scope_now = scope();
    let revision_now = revision();
    let mut state = lock_cache();
    reconcile(&mut state, &scope_now, revision_now);
    if let Some(hit) = state.entries.get(name) {
        return Some(Ok(hit.clone()));
    }
    if let Some((refused_at, message)) = state.failures.get(name) {
        if refused_at.elapsed() < REFUSAL_COOLDOWN {
            return Some(Err(crate::error::Error::msg(message.clone())));
        }
    }
    None
}

fn cached(name: &str) -> Result<Cached> {
    if let Some(hit) = lookup_cached(name) {
        return hit;
    }
    let _io = io_lock();
    if let Some(hit) = lookup_cached(name) {
        return hit;
    }
    let scope_now = scope();
    let revision_now = revision();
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
    #[cfg(test)]
    READ_SECRET_CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);

    if let Some(entry) = entry(name) {
        if should_query_keychain(name) {
            match entry.get_password() {
                Ok(value) => {
                    if !stably_signed() {
                        // Copy off the keychain so the next process (and this
                        // binary after a rebuild) never has to ask again.
                        let _ = write_fallback(name, &value);
                        let _ = write_mirror_marker(name);
                    }
                    return Ok(Cached {
                        value: Some(value),
                        store: SecretStore::Keychain,
                    });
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
    if write_keychain() {
        if let Some(entry) = entry(name) {
            if entry.set_password(value).is_ok() {
                // A previous fallback copy would otherwise linger in plain text.
                let _ = remove_fallback(name);
                let _ = remove_mirror_marker(name);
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
    }
    write_fallback(name, value)?;
    write_mirror_marker(name)?;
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
    cached(name)
        .map(|hit| hit.store)
        .unwrap_or(SecretStore::Missing)
}

/// True when any secret lives in the data folder rather than the OS keychain,
/// either because this is a self-contained install, because the binary is not
/// stably signed, or because no keychain was available.
pub fn uses_plaintext_fallback() -> bool {
    if data_dir_override() || !stably_signed() {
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
    if write_keychain() {
        if let Some(entry) = entry(name) {
            let _ = entry.delete_credential();
        }
    }
    let path = fallback_path(name)?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    let _ = remove_mirror_marker(name);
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

#[cfg(test)]
static READ_SECRET_CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TestEnv;

    #[test]
    fn an_adhoc_signature_is_not_stable() {
        let dump = "\
Executable=/tmp/app
Identifier=com.youshallnotcode.gate
CodeDirectory v=20400 size=564 flags=0x2(adhoc) hashes=12+2 location=embedded
Signature=adhoc
TeamIdentifier=not set
";
        assert!(!signature_is_stable(dump));
    }

    #[test]
    fn an_unsigned_binary_is_not_stable() {
        assert!(!signature_is_stable(
            "/tmp/app: code object is not signed at all"
        ));
    }

    #[test]
    fn a_developer_id_signature_is_stable() {
        let dump = "\
Executable=/tmp/app
Identifier=com.youshallnotcode.gate
Authority=Developer ID Application: Example (AB12CD34EF)
TeamIdentifier=AB12CD34EF
";
        assert!(signature_is_stable(dump));
    }

    #[test]
    fn set_secret_marks_a_file_mirror() {
        let env = TestEnv::new();
        set_secret(INTEGRITY_KEY, "aa").unwrap();
        assert!(
            mirror_path(INTEGRITY_KEY).unwrap().exists(),
            "unsigned/self-contained writes must leave a mirror marker so the next process does not ask the keychain"
        );
        assert!(env.dir.join(".integrity-key").exists());
        assert!(has_mirror(INTEGRITY_KEY));
    }

    #[test]
    fn a_stray_fallback_without_a_marker_is_not_a_mirror() {
        let env = TestEnv::new();
        std::fs::write(env.dir.join(".integrity-key"), "deadbeef").unwrap();
        assert!(
            !has_mirror(INTEGRITY_KEY),
            "a leftover .integrity-key from a denied prompt must not skip the real keychain item"
        );
    }

    #[test]
    fn delete_secret_removes_the_mirror_marker() {
        let _env = TestEnv::new();
        set_secret(INTEGRITY_KEY, "aa").unwrap();
        delete_secret(INTEGRITY_KEY).unwrap();
        assert!(!has_mirror(INTEGRITY_KEY));
        assert!(!fallback_path(INTEGRITY_KEY).unwrap().exists());
    }

    #[test]
    fn load_or_create_does_not_rotate_an_existing_key() {
        let _env = TestEnv::new();
        let first = load_or_create_integrity_key().unwrap();
        let second = load_or_create_integrity_key().unwrap();
        assert_eq!(first, second);
        assert_eq!(first.len(), 32);
    }

    #[test]
    fn concurrent_reads_share_one_backend_call() {
        let _env = TestEnv::new();
        set_secret("probe", "value").unwrap();
        bump_revision();
        READ_SECRET_CALLS.store(0, std::sync::atomic::Ordering::SeqCst);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    assert_eq!(get_secret("probe").unwrap().as_deref(), Some("value"));
                });
            }
        });
        assert_eq!(
            READ_SECRET_CALLS.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "overlapping cache misses must not each hit the backend (that stacked keychain dialogs)"
        );
    }

    #[test]
    fn uses_plaintext_fallback_in_a_self_contained_install() {
        let _env = TestEnv::new();
        assert!(uses_plaintext_fallback());
    }
}
