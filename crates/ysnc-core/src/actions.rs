use rand::Rng;

use crate::backend;
use crate::credentials;
use crate::db::Store;
use crate::error::{Error, Result};
use crate::integrity;
use crate::messaging::{
    self, completion_body, override_notice_body, override_request_body, tamper_override_request_body,
    MessagingProvider,
};
use crate::model::{Commitment, CommitmentState, OverrideDecision};
use crate::phones;
use crate::tamper;

const ACCEPTABLE_SEND_STATUSES: &[&str] = &[
    "QUEUED",
    "PENDING",
    "SENT",
    "DELIVERED",
    "ACCEPTED",
    "REGISTERED",
];

const PURPOSE_COMPLETION: &str = "completion";
const PURPOSE_OVERRIDE: &str = "override_request";
const PURPOSE_TAMPER: &str = "tamper_override_request";

pub fn recipient_numbers(store: &Store, contact_id: &str) -> Result<Vec<String>> {
    let contact = store.get_contact(contact_id)?;
    if contact.is_group {
        let mut numbers = contact.member_phones.clone();
        if !contact.phone.trim().is_empty() && !numbers.contains(&contact.phone) {
            numbers.insert(0, contact.phone);
        }
        if numbers.is_empty() {
            return Err(Error::msg("Group has no phone numbers"));
        }
        Ok(numbers)
    } else {
        if contact.phone.trim().is_empty() {
            return Err(Error::msg("Contact has no phone number"));
        }
        Ok(vec![contact.phone])
    }
}

fn require_display_name(store: &Store) -> Result<String> {
    let name = store.setting("display_name")?;
    if name.trim().is_empty() {
        return Err(Error::msg(
            "Set your name in Settings before sending accountability messages.",
        ));
    }
    Ok(name)
}

fn require_from_number(store: &Store) -> Result<String> {
    let from = store.setting("sendblue_from_number")?;
    if from.trim().is_empty() {
        return Err(Error::msg("Set your Sendblue from-number in Settings."));
    }
    Ok(from)
}

/// Outcome of messaging a contact that may be a group.
struct GroupDelivery {
    delivered: usize,
    total: usize,
    status: String,
    message_handle: String,
    first_error: Option<Error>,
}

impl GroupDelivery {
    fn summary_status(&self) -> String {
        if self.delivered == self.total {
            self.status.clone()
        } else {
            format!("PARTIAL {}/{} {}", self.delivered, self.total, self.status)
        }
    }
}

/// Sends to every recipient, records each one, and skips anybody a previous
/// attempt already reached. A retry after a partial group failure must not text
/// the same people twice.
fn send_to_all(
    store: &Store,
    record_id: &str,
    purpose: &str,
    contact_id: &str,
    body: &str,
    media_url: Option<&str>,
) -> Result<GroupDelivery> {
    let provider = messaging::load_sendblue()?;
    let from = require_from_number(store)?;
    let numbers = recipient_numbers(store, contact_id)?;
    let total = numbers.len();
    let mut delivered = 0usize;
    let mut status = String::new();
    let mut message_handle = String::new();
    let mut first_error = None;

    for number in numbers {
        if let Some(handle) = store.delivered_to(record_id, purpose, &number)? {
            delivered += 1;
            if message_handle.is_empty() {
                message_handle = handle;
            }
            if status.is_empty() {
                status = "DELIVERED".to_string();
            }
            continue;
        }
        match provider.send_text(&from, &number, body, media_url) {
            Ok(receipt) => {
                let acceptable = receipt.status.is_empty()
                    || ACCEPTABLE_SEND_STATUSES.contains(&receipt.status.as_str());
                if acceptable {
                    delivered += 1;
                    store.record_delivery(
                        record_id,
                        purpose,
                        &number,
                        "DELIVERED",
                        Some(&receipt.message_handle),
                    )?;
                    if message_handle.is_empty() {
                        message_handle = receipt.message_handle.clone();
                    }
                    status = receipt.status.clone();
                } else {
                    store.record_delivery(record_id, purpose, &number, &receipt.status, None)?;
                    first_error.get_or_insert_with(|| {
                        Error::Delivery(format!("Sendblue status {}", receipt.status))
                    });
                }
            }
            Err(err) => {
                store.record_delivery(record_id, purpose, &number, "FAILED", None)?;
                store.audit(Some(record_id), "sendblue_failure", &err.to_string())?;
                first_error.get_or_insert(err);
            }
        }
    }

    Ok(GroupDelivery {
        delivered,
        total,
        status,
        message_handle,
        first_error,
    })
}

pub fn complete_commitment(
    store: &Store,
    id: &str,
    evidence_value: Option<String>,
) -> Result<Commitment> {
    let mut row = store.get_commitment(id)?;
    if row.is_template {
        return Err(Error::msg("Cannot complete a recurring template"));
    }
    if matches!(
        row.state,
        CommitmentState::Completed | CommitmentState::OverrideApproved
    ) {
        return Err(Error::msg("This commitment is already closed"));
    }
    if let Some(evidence) = evidence_value {
        row.evidence_value = Some(evidence);
    }

    let display_name = require_display_name(store)?;
    row.state = CommitmentState::CompletionSubmitted;
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.audit(Some(&row.id), "completion_submitted", &row.task)?;

    let completed_at = chrono::Local::now();
    let stamp = completed_at.format("%I:%M %p").to_string();
    let body = completion_body(
        &display_name,
        &row.task,
        &stamp,
        row.evidence_value.as_deref(),
    );

    let delivery = send_to_all(
        store,
        &row.id,
        PURPOSE_COMPLETION,
        &row.contact_id,
        &body,
        None,
    )?;
    if delivery.delivered == 0 {
        let err = delivery
            .first_error
            .unwrap_or_else(|| Error::Delivery("Sendblue did not accept the message".into()));
        store.audit(Some(&row.id), "sendblue_failure", &err.to_string())?;
        return Err(err);
    }

    // At least one accountability recipient has it. That is the mechanism, so
    // the unlock happens now rather than waiting for anybody to reply.
    row.state = CommitmentState::Completed;
    row.completed_at = Some(completed_at.to_rfc3339());
    row.completion_declaration = Some(format!("{display_name} declared COMPLETE at {stamp}"));
    row.sendblue_delivery_status = Some(delivery.summary_status());
    row.sendblue_message_handle = Some(delivery.message_handle.clone());
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.audit(
        Some(&row.id),
        "completed",
        row.sendblue_delivery_status.as_deref().unwrap_or(""),
    )?;
    store.evaluate_lock()?;
    Ok(row)
}

pub fn request_override(store: &Store, id: &str, reason: &str) -> Result<Commitment> {
    if reason.trim().is_empty() {
        return Err(Error::msg("Override reason is required"));
    }
    let mut row = store.get_commitment(id)?;
    if row.is_template {
        return Err(Error::msg("Cannot override a template"));
    }
    if matches!(
        row.state,
        CommitmentState::Completed | CommitmentState::OverrideApproved
    ) {
        return Err(Error::msg("This commitment is already closed"));
    }

    if store.lock_mode() == crate::model::LockMode::Honor {
        return self_unlock_after_notice(store, row, reason.trim());
    }

    let display_name = require_display_name(store)?;
    let code = row
        .override_code
        .clone()
        .filter(|_| row.state == CommitmentState::OverrideRequested)
        .unwrap_or_else(generate_code);
    row.state = CommitmentState::OverrideRequested;
    row.override_reason = Some(reason.trim().to_string());
    row.override_code = Some(code.clone());
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.audit(Some(&row.id), "override_requested", reason)?;

    // Register before texting: an approver who replies to a request the backend
    // never heard of gets no unlock, and the retry path is invisible to them.
    let registration = backend::register_with_retry(store, &row, reason.trim());
    if let Err(err) = &registration {
        store.audit(Some(&row.id), "backend_register_failed", &err.to_string())?;
    }

    let body = override_request_body(&display_name, &row.task, reason.trim(), &code);
    let delivery = send_to_all(
        store,
        &row.id,
        PURPOSE_OVERRIDE,
        &row.contact_id,
        &body,
        None,
    )?;
    if delivery.delivered == 0 {
        let err = delivery
            .first_error
            .unwrap_or_else(|| Error::Delivery("Sendblue did not accept the message".into()));
        store.evaluate_lock()?;
        return Err(err);
    }
    row.sendblue_delivery_status = Some(delivery.summary_status());
    row.sendblue_message_handle = Some(delivery.message_handle.clone());
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.evaluate_lock()?;

    if let Err(err) = registration {
        return Err(Error::msg(format!(
            "Request sent, but the approval server did not accept it yet ({err}). The background \
             enforcer keeps retrying; coding stays locked until it registers and your contact \
             approves."
        )));
    }
    Ok(row)
}

/// Honor mode: the designated person still gets the override notice. Tools
/// unlock after that text is accepted. Nobody has to reply.
fn self_unlock_after_notice(
    store: &Store,
    mut row: Commitment,
    reason: &str,
) -> Result<Commitment> {
    let display_name = require_display_name(store)?;
    row.override_reason = Some(reason.to_string());
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.audit(Some(&row.id), "self_unlock_notice", reason)?;

    let body = override_notice_body(&display_name, &row.task, reason);
    let delivery = send_to_all(
        store,
        &row.id,
        PURPOSE_OVERRIDE,
        &row.contact_id,
        &body,
        None,
    )?;
    if delivery.delivered == 0 {
        let err = delivery
            .first_error
            .unwrap_or_else(|| Error::Delivery("Sendblue did not accept the message".into()));
        store.evaluate_lock()?;
        return Err(err);
    }

    let stamp = chrono::Local::now();
    row.state = CommitmentState::OverrideApproved;
    row.override_approver = Some("self".into());
    row.override_decided_at = Some(stamp.to_rfc3339());
    row.completed_at = Some(stamp.to_rfc3339());
    row.sendblue_delivery_status = Some(delivery.summary_status());
    row.sendblue_message_handle = Some(delivery.message_handle.clone());
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.audit(Some(&row.id), "self_unlocked", "honor")?;
    store.evaluate_lock()?;
    Ok(row)
}

/// Asks the accountability contact to clear a tamper lock. In accountable
/// mode the decision is theirs: there is no local button. Honor mode can
/// clear it on this computer — you can already unlock yourself.
pub fn request_tamper_override(store: &Store, contact_id: &str, reason: &str) -> Result<String> {
    if reason.trim().is_empty() {
        return Err(Error::msg(
            "Explain what happened before asking to clear it.",
        ));
    }
    let record = tamper::read(store.integrity_key())?
        .ok_or_else(|| Error::msg("There is no tamper lock to clear."))?;
    let display_name = require_display_name(store)?;
    let code = generate_code();
    store.set_setting(backend::TAMPER_OVERRIDE_ID, &record.id)?;
    store.set_setting(backend::TAMPER_OVERRIDE_CONTACT, contact_id)?;
    store.set_setting("tamper_override_code", &code)?;

    backend::register_tamper_override(store, &record.id, reason.trim(), &code, contact_id)?;
    let body = tamper_override_request_body(&display_name, &record.reason, reason.trim(), &code);
    let delivery = send_to_all(store, &record.id, PURPOSE_TAMPER, contact_id, &body, None)?;
    if delivery.delivered == 0 {
        return Err(delivery
            .first_error
            .unwrap_or_else(|| Error::Delivery("Sendblue did not accept the message".into())));
    }
    store.audit(None, "tamper_override_requested", &record.id)?;
    Ok(record.id)
}

/// Honor mode only. Accountable mode still requires an external yes.
pub fn clear_tamper_locally(store: &Store) -> Result<()> {
    if store.lock_mode() != crate::model::LockMode::Honor {
        return Err(Error::msg(
            "Someone else has to approve this. Switch to self-unlock in Setup if you want to clear it here.",
        ));
    }
    if !tamper::is_active() {
        return Err(Error::msg("There is no tamper lock to clear."));
    }
    tamper::clear()?;
    store.set_setting(backend::TAMPER_OVERRIDE_ID, "")?;
    store.set_setting(backend::TAMPER_OVERRIDE_CONTACT, "")?;
    store.set_setting("tamper_override_code", "")?;
    store.audit(None, "tamper_cleared_locally", "honor")?;
    store.evaluate_lock()?;
    Ok(())
}

fn verify_decision_signature(store: &Store, decision: &OverrideDecision) -> Result<()> {
    let secret = credentials::get_secret(credentials::OVERRIDE_SIGNING_SECRET)?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            Error::msg(
                "Override signing secret is not configured. Paste the backend secret in Settings.",
            )
        })?;
    let payload = integrity::override_decision_payload(
        &decision.commitment_id,
        decision.approved,
        &decision.approver,
        &decision.decided_at,
    );
    if !integrity::verify(secret.trim().as_bytes(), &payload, &decision.signature) {
        store.audit(
            Some(&decision.commitment_id),
            "override_signature_rejected",
            &decision.approver,
        )?;
        return Err(Error::msg("Override signature is invalid"));
    }
    Ok(())
}

/// The approver has to be one of the numbers the request was actually sent to.
/// A valid signature alone is not enough: it would accept a decision made by
/// whoever a re-pointed backend record happened to name.
fn verify_approver(store: &Store, decision: &OverrideDecision, contact_id: &str) -> Result<()> {
    let numbers = recipient_numbers(store, contact_id)?;
    if !phones::any_matches(&decision.approver, &numbers) {
        store.audit(
            Some(&decision.commitment_id),
            "override_approver_rejected",
            &decision.approver,
        )?;
        return Err(Error::msg(format!(
            "Override decision came from {}, who is not the accountability contact for this \
             commitment.",
            decision.approver
        )));
    }
    Ok(())
}

/// What an externally signed decision turned out to be about.
#[derive(Debug)]
pub enum DecisionOutcome {
    Commitment(Box<Commitment>),
    TamperCleared,
    TamperDenied,
}

/// Single entry point for decisions arriving from the backend.
pub fn apply_decision(store: &Store, decision: &OverrideDecision) -> Result<DecisionOutcome> {
    if is_tamper_decision(store, decision)? {
        return apply_tamper_decision(store, decision);
    }
    apply_override_decision(store, decision).map(|row| DecisionOutcome::Commitment(Box::new(row)))
}

pub fn apply_override_decision(store: &Store, decision: &OverrideDecision) -> Result<Commitment> {
    verify_decision_signature(store, decision)?;

    let mut row = store.get_commitment(&decision.commitment_id)?;
    if row.state == CommitmentState::OverrideApproved || row.state == CommitmentState::Completed {
        return Ok(row);
    }
    if row.state != CommitmentState::OverrideRequested
        && row.state != CommitmentState::OverrideDenied
    {
        return Err(Error::msg(
            "Override decision ignored because the commitment is not awaiting approval",
        ));
    }
    verify_approver(store, decision, &row.contact_id)?;

    row.state = if decision.approved {
        CommitmentState::OverrideApproved
    } else {
        CommitmentState::OverrideDenied
    };
    row.override_approver = Some(decision.approver.clone());
    row.override_decided_at = Some(decision.decided_at.clone());
    row.override_signature = Some(decision.signature.clone());
    if decision.approved {
        row.completed_at = Some(decision.decided_at.clone());
    }
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row)?;
    store.audit(
        Some(&row.id),
        if decision.approved {
            "override_approved"
        } else {
            "override_denied"
        },
        &decision.approver,
    )?;
    backend::clear_pending(store, &row.id)?;
    store.evaluate_lock()?;
    Ok(row)
}

fn is_tamper_decision(store: &Store, decision: &OverrideDecision) -> Result<bool> {
    let id = store.setting(backend::TAMPER_OVERRIDE_ID)?;
    Ok(!id.trim().is_empty() && id.trim() == decision.commitment_id)
}

/// Clears the tamper sentinel, but only on an externally signed approval from
/// the contact the request went to.
fn apply_tamper_decision(store: &Store, decision: &OverrideDecision) -> Result<DecisionOutcome> {
    verify_decision_signature(store, decision)?;
    let contact_id = store.setting(backend::TAMPER_OVERRIDE_CONTACT)?;
    if contact_id.trim().is_empty() {
        return Err(Error::msg("No contact recorded for this tamper request"));
    }
    verify_approver(store, decision, contact_id.trim())?;
    if !decision.approved {
        store.audit(None, "tamper_override_denied", &decision.approver)?;
        return Ok(DecisionOutcome::TamperDenied);
    }
    tamper::clear()?;
    store.set_setting(backend::TAMPER_OVERRIDE_ID, "")?;
    store.set_setting(backend::TAMPER_OVERRIDE_CONTACT, "")?;
    store.set_setting("tamper_override_code", "")?;
    store.audit(None, "tamper_override_approved", &decision.approver)?;
    store.evaluate_lock()?;
    Ok(DecisionOutcome::TamperCleared)
}

fn generate_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{commitment, contact, TestEnv};

    #[test]
    fn local_code_cannot_forge_override_without_secret() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        let created = commitment(&store);
        let decision = OverrideDecision {
            commitment_id: created.id,
            approved: true,
            approver: "+15555550123".into(),
            decided_at: chrono::Utc::now().to_rfc3339(),
            signature: "deadbeef".into(),
        };
        let err = apply_override_decision(&store, &decision).unwrap_err();
        assert!(err.to_string().contains("signing secret") || err.to_string().contains("invalid"));
    }

    fn awaiting_approval(store: &Store) -> Commitment {
        contact(store);
        let mut row = commitment(store);
        credentials::set_secret(credentials::OVERRIDE_SIGNING_SECRET, "unit-test-secret").unwrap();
        row.state = CommitmentState::OverrideRequested;
        row.override_reason = Some("ran out of day".into());
        row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
        store.write_commitment(&row).unwrap();
        row
    }

    fn sign_decision(id: &str, approved: bool, approver: &str, decided_at: &str) -> String {
        integrity::sign(
            b"unit-test-secret",
            &integrity::override_decision_payload(id, approved, approver, decided_at),
        )
    }

    #[test]
    fn signed_decision_from_a_stranger_is_refused() {
        let env = TestEnv::new();
        let store = env.open();
        let row = awaiting_approval(&store);

        let decided_at = chrono::Utc::now().to_rfc3339();
        let stranger = "+15555559999";
        let decision = OverrideDecision {
            commitment_id: row.id.clone(),
            approved: true,
            approver: stranger.into(),
            decided_at: decided_at.clone(),
            signature: sign_decision(&row.id, true, stranger, &decided_at),
        };
        let err = apply_override_decision(&store, &decision).unwrap_err();
        assert!(err.to_string().contains("not the accountability contact"));
        assert_eq!(
            store.get_commitment(&row.id).unwrap().state,
            CommitmentState::OverrideRequested
        );
        assert!(store.evaluate_lock().unwrap().locked());
    }

    #[test]
    fn signed_decision_from_the_contact_unlocks() {
        let env = TestEnv::new();
        let store = env.open();
        let row = awaiting_approval(&store);

        let decided_at = chrono::Utc::now().to_rfc3339();
        // Same person, formatted differently by the carrier.
        let approver = "+1 (555) 555-0123";
        let decision = OverrideDecision {
            commitment_id: row.id.clone(),
            approved: true,
            approver: approver.into(),
            decided_at: decided_at.clone(),
            signature: sign_decision(&row.id, true, approver, &decided_at),
        };
        let updated = apply_override_decision(&store, &decision).unwrap();
        assert_eq!(updated.state, CommitmentState::OverrideApproved);
        assert!(!store.evaluate_lock().unwrap().locked());
    }

    #[test]
    fn a_denied_override_stays_locked() {
        let env = TestEnv::new();
        let store = env.open();
        let row = awaiting_approval(&store);

        let decided_at = chrono::Utc::now().to_rfc3339();
        let approver = "+15555550123";
        let decision = OverrideDecision {
            commitment_id: row.id.clone(),
            approved: false,
            approver: approver.into(),
            decided_at: decided_at.clone(),
            signature: sign_decision(&row.id, false, approver, &decided_at),
        };
        let updated = apply_override_decision(&store, &decision).unwrap();
        assert_eq!(updated.state, CommitmentState::OverrideDenied);
        assert!(store.evaluate_lock().unwrap().locked());
    }

    #[test]
    fn a_tamper_lock_clears_only_on_an_approved_external_decision() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        credentials::set_secret(credentials::OVERRIDE_SIGNING_SECRET, "unit-test-secret").unwrap();

        let record =
            tamper::record(store.integrity_key(), "records were deleted", "install").unwrap();
        store
            .set_setting(backend::TAMPER_OVERRIDE_ID, &record.id)
            .unwrap();
        store
            .set_setting(backend::TAMPER_OVERRIDE_CONTACT, "c1")
            .unwrap();
        assert!(store.evaluate_lock().unwrap().locked());

        let decided_at = chrono::Utc::now().to_rfc3339();
        let stranger = "+15555559999";
        let from_stranger = OverrideDecision {
            commitment_id: record.id.clone(),
            approved: true,
            approver: stranger.into(),
            decided_at: decided_at.clone(),
            signature: sign_decision(&record.id, true, stranger, &decided_at),
        };
        assert!(apply_decision(&store, &from_stranger).is_err());
        assert!(tamper::is_active());

        let approver = "+15555550123";
        let from_contact = OverrideDecision {
            commitment_id: record.id.clone(),
            approved: true,
            approver: approver.into(),
            decided_at: decided_at.clone(),
            signature: sign_decision(&record.id, true, approver, &decided_at),
        };
        assert!(matches!(
            apply_decision(&store, &from_contact).unwrap(),
            DecisionOutcome::TamperCleared
        ));
        assert!(!tamper::is_active());
        assert!(!store.evaluate_lock().unwrap().locked());
    }

    #[test]
    fn honor_mode_complete_still_requires_the_text() {
        let env = TestEnv::new();
        let store = env.open();
        store.set_setting("lock_mode", "honor").unwrap();
        store.set_setting("display_name", "Alex").unwrap();
        contact(&store);
        let row = commitment(&store);
        assert!(store.evaluate_lock().unwrap().locked());
        let err = complete_commitment(&store, &row.id, None).unwrap_err();
        assert!(
            err.to_string().contains("Sendblue") || err.to_string().contains("from-number"),
            "unexpected error: {err}"
        );
        assert!(store.evaluate_lock().unwrap().locked());
        assert_ne!(
            store.get_commitment(&row.id).unwrap().state,
            CommitmentState::Completed
        );
    }

    #[test]
    fn honor_mode_give_up_still_requires_the_text() {
        let env = TestEnv::new();
        let store = env.open();
        store.set_setting("lock_mode", "honor").unwrap();
        store.set_setting("display_name", "Alex").unwrap();
        contact(&store);
        let row = commitment(&store);
        let err = request_override(&store, &row.id, "tired").unwrap_err();
        assert!(
            err.to_string().contains("Sendblue") || err.to_string().contains("from-number"),
            "unexpected error: {err}"
        );
        assert!(store.evaluate_lock().unwrap().locked());
        assert_ne!(
            store.get_commitment(&row.id).unwrap().state,
            CommitmentState::OverrideApproved
        );
    }

    #[test]
    fn honor_mode_give_up_requires_a_reason() {
        let env = TestEnv::new();
        let store = env.open();
        store.set_setting("lock_mode", "honor").unwrap();
        contact(&store);
        let row = commitment(&store);
        let err = request_override(&store, &row.id, "  ").unwrap_err();
        assert!(err.to_string().contains("reason"));
        assert!(store.evaluate_lock().unwrap().locked());
    }

    #[test]
    fn every_mode_refuses_a_missing_contact() {
        let env = TestEnv::new();
        let store = env.open();
        store.set_setting("lock_mode", "honor").unwrap();
        let err = store
            .create_from_input(crate::model::NewCommitment {
                task: "Gym".into(),
                description: String::new(),
                deadline: None,
                contact_id: String::new(),
                evidence_kind: crate::model::EvidenceKind::None,
                evidence_value: None,
                recurrence: crate::model::Recurrence::None,
            })
            .unwrap_err();
        assert!(err.to_string().contains("who gets a text"));
    }

    #[test]
    fn honor_mode_can_clear_tamper_locally() {
        let env = TestEnv::new();
        let store = env.open();
        store.set_setting("lock_mode", "honor").unwrap();
        tamper::record(store.integrity_key(), "records were deleted", "install").unwrap();
        assert!(tamper::is_active());
        clear_tamper_locally(&store).unwrap();
        assert!(!tamper::is_active());
    }

    #[test]
    fn accountable_mode_cannot_clear_tamper_locally() {
        let env = TestEnv::new();
        let store = env.open();
        store.set_setting("lock_mode", "accountable").unwrap();
        tamper::record(store.integrity_key(), "records were deleted", "install").unwrap();
        assert!(clear_tamper_locally(&store).is_err());
        assert!(tamper::is_active());
    }
}
