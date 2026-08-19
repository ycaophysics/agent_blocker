//! The tamper sentinel: a signed file that outlives the commitment database.
//!
//! Deleting or replacing `ysnc.db` used to unlock everything, because a fresh
//! database has no rows left to fail verification. The sentinel records that we
//! *did* detect a break, and the enforcer keeps the lock on while it exists.
//! In accountable mode, clearing it needs the same external approval as any
//! override. Honor mode can clear it locally because that mode already lets
//! you unlock yourself.

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::integrity;
use crate::model::new_id;
use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TamperRecord {
    /// Identifier used when asking the accountability contact to clear this.
    pub id: String,
    pub reason: String,
    pub detected_at: String,
    pub install_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedTamper {
    record: TamperRecord,
    hmac: String,
}

/// True whenever the sentinel file exists, readable or not. An unreadable
/// sentinel is still evidence that something was tampered with.
pub fn is_active() -> bool {
    paths::tamper_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn read(secret: &[u8]) -> Result<Option<TamperRecord>> {
    let path = paths::tamper_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&path)?;
    let signed: SignedTamper = match serde_json::from_str(&raw) {
        Ok(value) => value,
        Err(_) => return Ok(Some(unreadable_record())),
    };
    let payload = serde_json::to_string(&signed.record)?;
    if !integrity::verify(secret, &payload, &signed.hmac) {
        return Ok(Some(unreadable_record()));
    }
    Ok(Some(signed.record))
}

/// Records a tamper event once. Later detections keep the original record so the
/// override request the user already sent stays valid.
pub fn record(secret: &[u8], reason: &str, install_id: &str) -> Result<TamperRecord> {
    if let Some(existing) = read(secret)? {
        return Ok(existing);
    }
    let record = TamperRecord {
        id: format!("tamper-{}", new_id()),
        reason: reason.to_string(),
        detected_at: chrono::Utc::now().to_rfc3339(),
        install_id: install_id.to_string(),
    };
    write(secret, &record)?;
    Ok(record)
}

fn write(secret: &[u8], record: &TamperRecord) -> Result<()> {
    let payload = serde_json::to_string(record)?;
    let signed = SignedTamper {
        record: record.clone(),
        hmac: integrity::sign(secret, &payload),
    };
    paths::write_atomic(&paths::tamper_path()?, &serde_json::to_vec_pretty(&signed)?)?;
    Ok(())
}

/// Only reachable from an externally approved override decision.
pub fn clear() -> Result<()> {
    let path = paths::tamper_path()?;
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn unreadable_record() -> TamperRecord {
    TamperRecord {
        id: "tamper-unreadable".to_string(),
        reason: "The tamper record itself was edited or corrupted.".to_string(),
        detected_at: chrono::Utc::now().to_rfc3339(),
        install_id: String::new(),
    }
}
