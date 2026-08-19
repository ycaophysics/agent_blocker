//! Shared test scaffolding.
//!
//! `YSNC_DATA_DIR` is process-wide, so store tests take a lock and hold it for
//! the whole test. Setting it also keeps secrets out of the machine's real
//! keychain (see `credentials::use_keychain`).

use std::sync::{Mutex, MutexGuard};

use crate::db::Store;
use crate::model::{Contact, EvidenceKind, NewCommitment, Recurrence};

static TEST_LOCK: Mutex<()> = Mutex::new(());

pub struct TestEnv {
    pub dir: std::path::PathBuf,
    _guard: MutexGuard<'static, ()>,
}

impl Default for TestEnv {
    fn default() -> Self {
        Self::new()
    }
}

impl TestEnv {
    pub fn new() -> Self {
        let guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_path_buf();
        std::env::set_var("YSNC_DATA_DIR", &path);
        // Leak the directory so the path stays valid for the whole test.
        std::mem::forget(dir);
        Self {
            dir: path,
            _guard: guard,
        }
    }

    pub fn open(&self) -> Store {
        Store::open().unwrap()
    }
}

pub fn contact(store: &Store) {
    store
        .upsert_contact(&Contact {
            id: "c1".into(),
            name: "Alex".into(),
            phone: "+15555550123".into(),
            is_group: false,
            member_phones: vec![],
        })
        .unwrap();
}

/// Tests that create a task have already picked a mode. Production still
/// requires Setup to choose first.
pub fn choose_honor(store: &Store) {
    store.set_setting("lock_mode", "honor").unwrap();
}

pub fn commitment(store: &Store) -> crate::model::Commitment {
    if store.setting("lock_mode").unwrap_or_default().is_empty() {
        choose_honor(store);
    }
    store
        .create_from_input(NewCommitment {
            task: "Send 5 cold emails".into(),
            description: String::new(),
            deadline: None,
            contact_id: "c1".into(),
            evidence_kind: EvidenceKind::None,
            evidence_value: None,
            recurrence: Recurrence::None,
        })
        .unwrap()
}
