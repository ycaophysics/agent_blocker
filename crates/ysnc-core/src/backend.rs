use std::time::Duration;

use crate::credentials;
use crate::db::Store;
use crate::error::{Error, Result};
use crate::model::{new_id, Commitment, CommitmentState, OverrideDecision};

const TIMEOUT: Duration = Duration::from_secs(15);

/// Setting that remembers which override requests never reached the backend, so
/// the enforcer keeps retrying instead of leaving the user stuck.
pub const PENDING_REGISTRATIONS: &str = "pending_backend_registrations";
pub const TAMPER_OVERRIDE_ID: &str = "tamper_override_id";
pub const TAMPER_OVERRIDE_CONTACT: &str = "tamper_override_contact_id";

fn client() -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| Error::Http(e.to_string()))
}

fn base_url(store: &Store) -> Result<String> {
    let url = store.setting("backend_url")?;
    if url.trim().is_empty() {
        return Err(Error::msg("Backend URL is not configured in Settings."));
    }
    Ok(url.trim().trim_end_matches('/').to_string())
}

fn token() -> Result<String> {
    credentials::get_secret(credentials::BACKEND_CLIENT_TOKEN)?
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .ok_or_else(|| {
            Error::msg(
                "Backend client token is not configured. Paste CLIENT_API_TOKEN from the backend \
                 into Settings.",
            )
        })
}

pub fn pending_registrations(store: &Store) -> Result<Vec<String>> {
    Ok(store
        .setting(PENDING_REGISTRATIONS)?
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

fn set_pending(store: &Store, ids: &[String]) -> Result<()> {
    store.set_setting(PENDING_REGISTRATIONS, &ids.join(","))
}

pub fn mark_pending(store: &Store, id: &str) -> Result<()> {
    let mut ids = pending_registrations(store)?;
    if !ids.iter().any(|existing| existing == id) {
        ids.push(id.to_string());
        set_pending(store, &ids)?;
    }
    Ok(())
}

pub fn clear_pending(store: &Store, id: &str) -> Result<()> {
    let ids: Vec<String> = pending_registrations(store)?
        .into_iter()
        .filter(|existing| existing != id)
        .collect();
    set_pending(store, &ids)
}

fn post_override(
    store: &Store,
    commitment_id: &str,
    task: &str,
    reason: &str,
    code: &str,
    contact_id: &str,
) -> Result<()> {
    let settings = store.app_settings()?;
    let contact = store.get_contact(contact_id)?;
    let payload = serde_json::json!({
        "commitmentId": commitment_id,
        "task": task,
        "reason": reason,
        "code": code,
        "displayName": settings.display_name,
        "contactPhone": contact.phone,
        "memberPhones": contact.member_phones,
    });
    let response = client()?
        .post(format!("{}/overrides", base_url(store)?))
        .bearer_auth(token()?)
        .json(&payload)
        .send()
        .map_err(|e| Error::Http(e.to_string()))?;
    if !response.status().is_success() {
        let status = response.status();
        let detail = response.text().unwrap_or_default();
        return Err(Error::Http(format!(
            "backend register failed: {status} {detail}"
        )));
    }
    clear_pending(store, commitment_id)?;
    Ok(())
}

pub fn register_override(store: &Store, row: &Commitment, reason: &str) -> Result<()> {
    post_override(
        store,
        &row.id,
        &row.task,
        reason,
        row.override_code.as_deref().unwrap_or_default(),
        &row.contact_id,
    )
}

/// Registration the enforcer retries in the background. Sending the text but
/// failing to register would otherwise leave an override nobody can approve.
pub fn register_with_retry(store: &Store, row: &Commitment, reason: &str) -> Result<()> {
    let mut last = Err(Error::msg("not attempted"));
    for attempt in 0..3 {
        last = register_override(store, row, reason);
        if last.is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(400 * (attempt + 1)));
    }
    mark_pending(store, &row.id)?;
    last
}

pub fn register_tamper_override(
    store: &Store,
    record_id: &str,
    reason: &str,
    code: &str,
    contact_id: &str,
) -> Result<()> {
    post_override(
        store,
        record_id,
        "Restore tampered commitment records",
        reason,
        code,
        contact_id,
    )
}

/// Checks everything setup can get wrong, in the order a person would hit it:
/// wrong URL, backend not configured, wrong client token, mismatched signing
/// secret. The last one is the nasty case — it fails silently at the worst
/// possible moment, while you are locked out waiting for an approval that the
/// client will refuse.
pub fn check_connection(store: &Store) -> Result<String> {
    let base = base_url(store)?;
    let client = client()?;

    let health = client
        .get(format!("{base}/health"))
        .send()
        .map_err(|e| Error::msg(format!("Could not reach {base}: {e}")))?;
    if !health.status().is_success() {
        return Err(Error::msg(format!(
            "{base} answered {} for /health",
            health.status()
        )));
    }
    let body: serde_json::Value = health
        .json()
        .map_err(|_| Error::msg("That URL answered, but it is not this backend."))?;
    if body.get("app").and_then(|v| v.as_str()) != Some("you-shall-not-code") {
        return Err(Error::msg(
            "Something answered at that URL, but it is not the override backend.",
        ));
    }
    if !body
        .get("configured")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return Err(Error::msg(
            "Backend is reachable but refuses to work: its secrets are missing or still              placeholders. Check the environment variables where it is hosted.",
        ));
    }

    // A commitment id that cannot exist: 404 means the token was accepted.
    let probe = client
        .get(format!("{base}/overrides/connection-probe-{}", new_id()))
        .bearer_auth(token()?)
        .send()
        .map_err(|e| Error::Http(e.to_string()))?;
    match probe.status() {
        reqwest::StatusCode::NOT_FOUND => {}
        reqwest::StatusCode::UNAUTHORIZED => {
            return Err(Error::msg(
                "Backend rejected the client token. It must match CLIENT_API_TOKEN where the                  backend is hosted.",
            ));
        }
        other => return Err(Error::msg(format!("Backend answered {other} unexpectedly"))),
    }

    let nonce = new_id();
    let response = client
        .get(format!("{base}/signing-check"))
        .query(&[("nonce", &nonce)])
        .bearer_auth(token()?)
        .send()
        .map_err(|e| Error::Http(e.to_string()))?;
    if !response.status().is_success() {
        return Err(Error::msg(format!(
            "Backend answered {} for the signing check",
            response.status()
        )));
    }
    let body: serde_json::Value = response.json().map_err(|e| Error::Http(e.to_string()))?;
    let theirs = body.get("signature").and_then(|v| v.as_str()).unwrap_or("");
    let secret = credentials::get_secret(credentials::OVERRIDE_SIGNING_SECRET)?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| Error::msg("Override signing secret is not set in Settings."))?;
    if !crate::integrity::verify(secret.trim().as_bytes(), &nonce, theirs) {
        return Err(Error::msg(
            "Override signing secret does not match the backend. Approvals would be rejected.              Copy OVERRIDE_SIGNING_SECRET from the backend into Settings.",
        ));
    }

    Ok(
        "Connected. Backend is configured, the client token works, and the signing secret matches."
            .to_string(),
    )
}

enum Fetched {
    Decision(Box<OverrideDecision>),
    NotRegistered,
    Undecided,
}

fn fetch(store: &Store, id: &str) -> Result<Fetched> {
    let response = client()?
        .get(format!("{}/overrides/{id}", base_url(store)?))
        .bearer_auth(token()?)
        .send()
        .map_err(|e| Error::Http(e.to_string()))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Fetched::NotRegistered);
    }
    if !response.status().is_success() {
        return Err(Error::Http(format!(
            "backend poll failed: {}",
            response.status()
        )));
    }
    let body: serde_json::Value = response.json().map_err(|e| Error::Http(e.to_string()))?;
    let status = body.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if status != "OVERRIDE_APPROVED" && status != "OVERRIDE_DENIED" {
        return Ok(Fetched::Undecided);
    }
    let Some(signature) = body.get("signature").and_then(|v| v.as_str()) else {
        return Ok(Fetched::Undecided);
    };
    Ok(Fetched::Decision(Box::new(OverrideDecision {
        commitment_id: id.to_string(),
        approved: status == "OVERRIDE_APPROVED",
        approver: body
            .get("approver")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string(),
        decided_at: body
            .get("decidedAt")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        signature: signature.to_string(),
    })))
}

/// Polls every request awaiting a decision. A request the backend has never seen
/// is re-registered here: polling used to be GET-only, so a registration lost to
/// a backend outage stayed lost.
pub fn poll_decisions(store: &Store) -> Result<Vec<OverrideDecision>> {
    if store.setting("backend_url")?.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut decisions = Vec::new();

    for row in store.list_instances()? {
        if row.state != CommitmentState::OverrideRequested {
            continue;
        }
        match fetch(store, &row.id) {
            Ok(Fetched::Decision(decision)) => decisions.push(*decision),
            Ok(Fetched::NotRegistered) => {
                let reason = row.override_reason.clone().unwrap_or_default();
                match register_override(store, &row, &reason) {
                    Ok(()) => {
                        store.audit(Some(&row.id), "backend_register_retry_ok", "")?;
                    }
                    // Silent on failure: this runs every few seconds and the
                    // pending marker is what the UI reports.
                    Err(_) => mark_pending(store, &row.id)?,
                }
            }
            Ok(Fetched::Undecided) => {}
            Err(_) => continue,
        }
    }

    let tamper_id = store.setting(TAMPER_OVERRIDE_ID)?;
    if !tamper_id.trim().is_empty() {
        if let Ok(Fetched::Decision(decision)) = fetch(store, tamper_id.trim()) {
            decisions.push(*decision);
        }
    }

    Ok(decisions)
}
