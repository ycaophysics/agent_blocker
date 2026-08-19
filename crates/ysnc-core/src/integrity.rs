use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::{Error, Result};
use crate::model::Commitment;

type HmacSha256 = Hmac<Sha256>;

pub fn sign(secret: &[u8], payload: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC key");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn verify(secret: &[u8], payload: &str, signature: &str) -> bool {
    let expected = sign(secret, payload);
    constant_time_eq(&expected, signature)
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Every field of the record except the signature itself. Evidence, delivery
/// receipts and override metadata are part of the accountability history, so
/// editing them in place has to break the signature too.
pub fn commitment_payload(row: &Commitment) -> String {
    let fields: [&str; 22] = [
        &row.id,
        &row.task,
        &row.description,
        row.deadline.as_deref().unwrap_or_default(),
        &row.contact_id,
        row.evidence_kind.as_str(),
        row.evidence_value.as_deref().unwrap_or_default(),
        row.recurrence.as_str(),
        if row.is_template { "1" } else { "0" },
        row.template_id.as_deref().unwrap_or_default(),
        row.period_key.as_deref().unwrap_or_default(),
        row.state.as_str(),
        &row.created_at,
        row.completed_at.as_deref().unwrap_or_default(),
        row.completion_declaration.as_deref().unwrap_or_default(),
        row.sendblue_delivery_status.as_deref().unwrap_or_default(),
        row.sendblue_message_handle.as_deref().unwrap_or_default(),
        row.override_reason.as_deref().unwrap_or_default(),
        row.override_code.as_deref().unwrap_or_default(),
        row.override_approver.as_deref().unwrap_or_default(),
        row.override_decided_at.as_deref().unwrap_or_default(),
        row.override_signature.as_deref().unwrap_or_default(),
    ];
    // Field separator that cannot appear in a field, so no two records can be
    // massaged into the same payload.
    fields.join("\u{1f}")
}

/// The payload signed before evidence, delivery and override fields were
/// covered. Kept so a database written by 0.1 still verifies; rows are re-signed
/// with the current payload on upgrade rather than being reported as tampered.
pub(crate) fn commitment_payload_v1(row: &Commitment) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        row.id,
        row.task,
        row.description,
        row.deadline.clone().unwrap_or_default(),
        row.contact_id,
        row.recurrence.as_str(),
        row.is_template,
        row.template_id.clone().unwrap_or_default(),
        row.period_key.clone().unwrap_or_default(),
        row.state.as_str(),
        row.created_at,
        row.completed_at.clone().unwrap_or_default(),
    )
}

pub fn sign_commitment(secret: &[u8], row: &Commitment) -> String {
    sign(secret, &commitment_payload(row))
}

/// True when the row carries a signature in the current format.
pub fn is_current_signature(secret: &[u8], row: &Commitment) -> bool {
    verify(secret, &commitment_payload(row), &row.integrity)
}

pub fn verify_commitment(secret: &[u8], row: &Commitment) -> Result<()> {
    if is_current_signature(secret, row)
        || verify(secret, &commitment_payload_v1(row), &row.integrity)
    {
        Ok(())
    } else {
        Err(Error::Integrity)
    }
}

/// Backend-issued override decision. Local code must never mint this.
pub fn override_decision_payload(
    commitment_id: &str,
    approved: bool,
    approver: &str,
    decided_at: &str,
) -> String {
    let decision = if approved {
        "OVERRIDE_APPROVED"
    } else {
        "OVERRIDE_DENIED"
    };
    format!("{commitment_id}:{decision}:{approver}:{decided_at}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_round_trip() {
        let secret = b"test-secret";
        let sig = sign(secret, "hello");
        assert!(verify(secret, "hello", &sig));
        assert!(!verify(secret, "hello!", &sig));
    }
}
