use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::integrity;
use crate::model::LockSnapshot;
use crate::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedLock {
    snapshot: LockSnapshot,
    hmac: String,
}

/// The snapshot shape 0.1 signed. A lock file written by that version still
/// verifies, so upgrading does not look like tampering. The next write replaces
/// it with the current format.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotV1<'a> {
    locked: bool,
    tasks: &'a [String],
    updated_at: &'a str,
}

fn payload_v1(snapshot: &LockSnapshot) -> Result<String> {
    Ok(serde_json::to_string(&SnapshotV1 {
        locked: snapshot.locked,
        tasks: &snapshot.tasks,
        updated_at: &snapshot.updated_at,
    })?)
}

pub fn write_lock(secret: &[u8], snapshot: &LockSnapshot) -> Result<()> {
    let payload = serde_json::to_string(snapshot)?;
    let signed = SignedLock {
        snapshot: snapshot.clone(),
        hmac: integrity::sign(secret, &payload),
    };
    paths::write_atomic(&paths::lock_path()?, &serde_json::to_vec_pretty(&signed)?)?;
    Ok(())
}

pub fn read_lock(secret: &[u8]) -> Result<Option<LockSnapshot>> {
    let path = paths::lock_path()?;
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)?;
    let signed: SignedLock = serde_json::from_str(&raw)?;
    let payload = serde_json::to_string(&signed.snapshot)?;
    if !integrity::verify(secret, &payload, &signed.hmac)
        && !integrity::verify(secret, &payload_v1(&signed.snapshot)?, &signed.hmac)
    {
        return Err(crate::error::Error::Integrity);
    }
    Ok(Some(signed.snapshot))
}

/// Fail closed: an unreadable or edited lock file counts as locked, and so does
/// a live tamper sentinel even when the database says there is nothing to do.
pub fn fail_closed_locked(secret: &[u8]) -> bool {
    if crate::tamper::is_active() {
        return true;
    }
    match read_lock(secret) {
        Ok(Some(snapshot)) => snapshot.locked,
        Ok(None) => false,
        Err(_) => true,
    }
}
