//! End-to-end override flow against the real FastAPI backend.
//!
//! Covers the seam the unit tests cannot: the Rust client registering a request,
//! an inbound Sendblue reply deciding it, and the desktop verifying the
//! backend's HMAC before unlocking. Skipped when the Python backend cannot run
//! here (no python, or dependencies not installed).

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use ysnc_core::actions::{apply_decision, DecisionOutcome};
use ysnc_core::db::Store;
use ysnc_core::model::{
    Commitment, CommitmentState, Contact, EvidenceKind, NewCommitment, Recurrence,
};
use ysnc_core::{backend, credentials, integrity};

const SIGNING: &str = "integration-test-override-signing-secret-0123456789";
const WEBHOOK: &str = "integration-test-webhook-secret";
const TOKEN: &str = "integration-test-client-token";
const CONTACT: &str = "+15555550123";
const STRANGER: &str = "+15555559999";

/// `YSNC_DATA_DIR` is process-wide, so these tests run one at a time.
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Backend {
    child: Child,
    port: u16,
}

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn backend_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../backend")
}

fn python_available() -> bool {
    Command::new("python")
        .args(["-c", "import fastapi, uvicorn"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a free port")
        .local_addr()
        .unwrap()
        .port()
}

fn start_backend(db: &PathBuf) -> Option<Backend> {
    if !python_available() {
        eprintln!("skipping: python with fastapi/uvicorn is not available");
        return None;
    }
    let port = free_port();
    let child = Command::new("python")
        .args([
            "-m",
            "uvicorn",
            "app.main:app",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .current_dir(backend_dir())
        .env("YSNC_SERVER_DB", db)
        .env("OVERRIDE_SIGNING_SECRET", SIGNING)
        .env("SENDBLUE_WEBHOOK_SECRET", WEBHOOK)
        .env("CLIENT_API_TOKEN", TOKEN)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut backend = Backend { child, port };

    let client = reqwest::blocking::Client::new();
    let deadline = Instant::now() + Duration::from_secs(45);
    while Instant::now() < deadline {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{port}/health"))
            .timeout(Duration::from_secs(2))
            .send()
        {
            if response.status().is_success() {
                return Some(backend);
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if let Some(stderr) = backend.child.stderr.take() {
        for line in BufReader::new(stderr)
            .lines()
            .map_while(Result::ok)
            .take(20)
        {
            eprintln!("backend: {line}");
        }
    }
    eprintln!("skipping: backend did not become healthy");
    None
}

fn awaiting_approval(store: &Store) -> Commitment {
    store.set_setting("lock_mode", "accountable").unwrap();
    store
        .upsert_contact(&Contact {
            id: "c1".into(),
            name: "Alex".into(),
            phone: CONTACT.into(),
            is_group: false,
            member_phones: vec![],
        })
        .unwrap();
    let mut row = store
        .create_from_input(NewCommitment {
            task: "Send 5 cold emails".into(),
            description: String::new(),
            deadline: None,
            contact_id: "c1".into(),
            evidence_kind: EvidenceKind::None,
            evidence_value: None,
            recurrence: Recurrence::None,
        })
        .unwrap();
    row.state = CommitmentState::OverrideRequested;
    row.override_reason = Some("Ran out of day".into());
    row.override_code = Some("RIGHT1".into());
    row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row).unwrap();
    row
}

fn reply(port: u16, from: &str, content: &str, handle: &str) -> serde_json::Value {
    reqwest::blocking::Client::new()
        .post(format!("http://127.0.0.1:{port}/webhooks/sendblue"))
        .header("sb-signing-secret", WEBHOOK)
        .json(&serde_json::json!({
            "message_handle": handle,
            "from_number": from,
            "content": content,
            "is_outbound": false,
        }))
        .send()
        .expect("webhook reachable")
        .json()
        .expect("json body")
}

#[test]
fn an_override_unlocks_only_after_the_contact_approves() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("YSNC_DATA_DIR", dir.path());
    let server_db = dir.path().join("server.db");
    let Some(backend_process) = start_backend(&server_db) else {
        return;
    };
    let port = backend_process.port;

    let store = Store::open().unwrap();
    store
        .set_setting("backend_url", &format!("http://127.0.0.1:{port}"))
        .unwrap();
    store.set_setting("display_name", "Yuxuan").unwrap();
    credentials::set_secret(credentials::OVERRIDE_SIGNING_SECRET, SIGNING).unwrap();
    credentials::set_secret(credentials::BACKEND_CLIENT_TOKEN, TOKEN).unwrap();
    let row = awaiting_approval(&store);

    backend::register_override(&store, &row, "Ran out of day").expect("registers");
    assert!(store.evaluate_lock().unwrap().locked());

    // Nothing decided yet.
    assert!(backend::poll_decisions(&store).unwrap().is_empty());

    // A stranger quoting the right code is refused by the backend.
    let ignored = reply(port, STRANGER, "APPROVE RIGHT1", "h-stranger");
    assert!(ignored.get("status").is_none(), "stranger must not decide");
    assert!(backend::poll_decisions(&store).unwrap().is_empty());

    // The contact quoting the wrong code is refused too.
    let ignored = reply(port, CONTACT, "APPROVE WRONG1", "h-wrong-code");
    assert!(
        ignored.get("status").is_none(),
        "wrong code must not decide"
    );
    assert!(backend::poll_decisions(&store).unwrap().is_empty());
    assert_eq!(
        store.get_commitment(&row.id).unwrap().state,
        CommitmentState::OverrideRequested
    );

    // The real thing.
    let decided = reply(port, CONTACT, "APPROVE RIGHT1", "h-approve");
    assert_eq!(decided["status"], "OVERRIDE_APPROVED");

    let decisions = backend::poll_decisions(&store).unwrap();
    assert_eq!(decisions.len(), 1);
    match apply_decision(&store, &decisions[0]).unwrap() {
        DecisionOutcome::Commitment(updated) => {
            assert_eq!(updated.state, CommitmentState::OverrideApproved);
            assert_eq!(updated.override_approver.as_deref(), Some(CONTACT));
        }
        other => panic!("unexpected outcome {other:?}"),
    }
    assert!(!store.evaluate_lock().unwrap().locked());
}

#[test]
fn a_registration_lost_to_an_outage_is_retried_by_polling() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("YSNC_DATA_DIR", dir.path());
    let server_db = dir.path().join("server.db");
    let Some(backend_process) = start_backend(&server_db) else {
        return;
    };
    let port = backend_process.port;

    let store = Store::open().unwrap();
    store.set_setting("display_name", "Yuxuan").unwrap();
    credentials::set_secret(credentials::OVERRIDE_SIGNING_SECRET, SIGNING).unwrap();
    credentials::set_secret(credentials::BACKEND_CLIENT_TOKEN, TOKEN).unwrap();

    // The request exists locally but the backend never heard of it, which is
    // what a backend outage during "Request override" leaves behind.
    store
        .set_setting("backend_url", &format!("http://127.0.0.1:{port}"))
        .unwrap();
    let row = awaiting_approval(&store);
    backend::mark_pending(&store, &row.id).unwrap();

    // Polling re-registers it instead of only ever issuing GETs.
    assert!(backend::poll_decisions(&store).unwrap().is_empty());
    assert!(
        backend::pending_registrations(&store).unwrap().is_empty(),
        "the pending marker clears once the request lands"
    );

    let decided = reply(port, CONTACT, "APPROVE RIGHT1", "h-approve");
    assert_eq!(decided["status"], "OVERRIDE_APPROVED");
    let decisions = backend::poll_decisions(&store).unwrap();
    assert_eq!(decisions.len(), 1);
    apply_decision(&store, &decisions[0]).unwrap();
    assert!(!store.evaluate_lock().unwrap().locked());
}

#[test]
fn the_connection_test_names_what_is_wrong() {
    let _guard = TEST_LOCK.lock().unwrap_or_else(|err| err.into_inner());
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("YSNC_DATA_DIR", dir.path());
    let server_db = dir.path().join("server.db");
    let Some(backend_process) = start_backend(&server_db) else {
        return;
    };
    let port = backend_process.port;
    let store = Store::open().unwrap();

    // No URL configured.
    store.set_setting("backend_url", "").unwrap();
    let err = backend::check_connection(&store).unwrap_err().to_string();
    assert!(err.contains("Backend URL"), "{err}");

    // A URL that is not this backend.
    store
        .set_setting("backend_url", "http://127.0.0.1:1")
        .unwrap();
    let err = backend::check_connection(&store).unwrap_err().to_string();
    assert!(err.contains("Could not reach"), "{err}");

    // Right URL, wrong client token.
    store
        .set_setting("backend_url", &format!("http://127.0.0.1:{port}"))
        .unwrap();
    credentials::set_secret(credentials::BACKEND_CLIENT_TOKEN, "wrong-token").unwrap();
    let err = backend::check_connection(&store).unwrap_err().to_string();
    assert!(err.contains("client token"), "{err}");

    // Right token, mismatched signing secret. This is the failure that would
    // otherwise stay invisible until an approval arrived and was rejected.
    credentials::set_secret(credentials::BACKEND_CLIENT_TOKEN, TOKEN).unwrap();
    credentials::set_secret(credentials::OVERRIDE_SIGNING_SECRET, "not-the-same-secret").unwrap();
    let err = backend::check_connection(&store).unwrap_err().to_string();
    assert!(err.contains("signing secret does not match"), "{err}");

    // Everything correct.
    credentials::set_secret(credentials::OVERRIDE_SIGNING_SECRET, SIGNING).unwrap();
    let ok = backend::check_connection(&store).unwrap();
    assert!(ok.starts_with("Connected"), "{ok}");
}
