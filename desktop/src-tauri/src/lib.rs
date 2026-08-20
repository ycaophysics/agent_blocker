use std::ops::Deref;
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde::Deserialize;
use ysnc_core::actions::{
    apply_decision, clear_tamper_locally, complete_commitment, request_override,
};
use ysnc_core::db::Store;
use ysnc_core::model::{
    new_id, AppSettings, AuditEvent, Commitment, Contact, MatchKind, NewCommitment, ProtectedTool,
    TodaySnapshot,
};

// Commands are declared `async` so Tauri runs them on its thread pool instead of
// the main thread. They are synchronous functions doing blocking work (SQLite,
// HTTP, files); on the main thread that work freezes the window.
fn map_err(err: ysnc_core::Error) -> String {
    err.to_string()
}

/// One connection for the UI process. Opening a store reads the integrity key,
/// and the window polls three commands at once; reusing the connection keeps
/// those polls off the keychain path.
fn store_slot() -> &'static Mutex<Option<Store>> {
    static SLOT: OnceLock<Mutex<Option<Store>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

struct OpenStore {
    guard: MutexGuard<'static, Option<Store>>,
}

impl Deref for OpenStore {
    type Target = Store;
    fn deref(&self) -> &Store {
        self.guard.as_ref().expect("open_store populates the slot")
    }
}

fn open_store() -> Result<OpenStore, String> {
    let mut guard = store_slot()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.is_none() {
        *guard = Some(Store::open().map_err(map_err)?);
    }
    Ok(OpenStore { guard })
}

#[tauri::command(async)]
fn get_today() -> Result<TodaySnapshot, String> {
    let store = open_store()?;
    store.expire_overdue().map_err(map_err)?;
    if let Ok(decisions) = ysnc_core::backend::poll_decisions(&store) {
        for decision in decisions {
            let _ = apply_decision(&store, &decision);
        }
    }
    let now = chrono::Local::now();
    for template in store.list_templates().map_err(map_err)? {
        if template.state == ysnc_core::model::CommitmentState::Active {
            let _ = store.activate_template(&template, now);
        }
    }
    let state = store.evaluate_lock().map_err(map_err)?;
    // A failure to start the enforcer is reported, not swallowed: the UI must
    // never show LOCKED while nothing is enforcing it.
    let enforcer_error = match ysnc_core::startup::spawn_enforcer() {
        Ok(()) => None,
        Err(err) => Some(err.to_string()),
    };
    let tamper_override_requested = !store
        .setting(ysnc_core::backend::TAMPER_OVERRIDE_ID)
        .unwrap_or_default()
        .trim()
        .is_empty();
    Ok(TodaySnapshot {
        locked: state.snapshot.locked,
        commitments: store.locking_commitments().map_err(map_err)?,
        enforcer_running: ysnc_core::startup::enforcer_running(),
        tamper_detected: state.tamper.is_some(),
        tamper: state.tamper,
        tamper_override_requested,
        enforcer_error,
        unregistered_overrides: ysnc_core::backend::pending_registrations(&store)
            .unwrap_or_default(),
    })
}

#[tauri::command(async)]
fn create_commitment(input: NewCommitment) -> Result<Commitment, String> {
    let store = open_store()?;
    let row = store.create_from_input(input).map_err(map_err)?;
    store.evaluate_lock().map_err(map_err)?;
    let _ = ysnc_core::startup::spawn_enforcer();
    Ok(row)
}

#[tauri::command(async)]
fn complete(id: String, evidence: Option<String>) -> Result<Commitment, String> {
    let store = open_store()?;
    complete_commitment(&store, &id, evidence).map_err(map_err)
}

#[tauri::command(async)]
fn override_request(id: String, reason: String) -> Result<Commitment, String> {
    let store = open_store()?;
    request_override(&store, &id, &reason).map_err(map_err)
}

#[tauri::command(async)]
fn list_history() -> Result<Vec<Commitment>, String> {
    let store = open_store()?;
    store.list_instances().map_err(map_err)
}

#[tauri::command(async)]
fn list_contacts() -> Result<Vec<Contact>, String> {
    open_store()?.list_contacts().map_err(map_err)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContactInput {
    id: Option<String>,
    name: String,
    phone: String,
    is_group: bool,
    member_phones: Vec<String>,
}

#[tauri::command(async)]
fn save_contact(input: ContactInput) -> Result<Contact, String> {
    if input.name.trim().is_empty() || input.phone.trim().is_empty() {
        return Err("Name and phone number are required".into());
    }
    let contact = Contact {
        id: input.id.filter(|s| !s.is_empty()).unwrap_or_else(new_id),
        name: input.name.trim().to_string(),
        phone: input.phone.trim().to_string(),
        is_group: input.is_group,
        member_phones: input
            .member_phones
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
    };
    let store = open_store()?;
    store.upsert_contact(&contact).map_err(map_err)?;
    Ok(contact)
}

#[tauri::command(async)]
fn delete_contact(id: String) -> Result<(), String> {
    open_store()?.delete_contact(&id).map_err(map_err)
}

#[tauri::command(async)]
fn get_settings() -> Result<AppSettings, String> {
    open_store()?.app_settings().map_err(map_err)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsInput {
    display_name: String,
    backend_url: String,
    sendblue_from_number: String,
    sendblue_api_key_id: Option<String>,
    sendblue_api_secret: Option<String>,
    override_signing_secret: Option<String>,
    backend_client_token: Option<String>,
    lock_mode: Option<String>,
}

#[tauri::command(async)]
fn save_settings(input: SettingsInput) -> Result<AppSettings, String> {
    let store = open_store()?;
    store
        .set_setting("display_name", input.display_name.trim())
        .map_err(map_err)?;
    store
        .set_setting("backend_url", input.backend_url.trim())
        .map_err(map_err)?;
    store
        .set_setting("sendblue_from_number", input.sendblue_from_number.trim())
        .map_err(map_err)?;
    if let Some(mode) = input.lock_mode {
        if ysnc_core::model::LockMode::parse(mode.trim()).is_some() {
            store.set_setting("lock_mode", mode.trim()).map_err(map_err)?;
        }
    }
    if let Some(key) = input.sendblue_api_key_id {
        if !key.trim().is_empty() {
            ysnc_core::credentials::set_secret(ysnc_core::credentials::SENDBLUE_KEY_ID, key.trim())
                .map_err(map_err)?;
        }
    }
    if let Some(secret) = input.sendblue_api_secret {
        if !secret.trim().is_empty() {
            ysnc_core::credentials::set_secret(
                ysnc_core::credentials::SENDBLUE_SECRET,
                secret.trim(),
            )
            .map_err(map_err)?;
        }
    }
    if let Some(secret) = input.override_signing_secret {
        if !secret.trim().is_empty() {
            ysnc_core::credentials::set_secret(
                ysnc_core::credentials::OVERRIDE_SIGNING_SECRET,
                secret.trim(),
            )
            .map_err(map_err)?;
        }
    }
    if let Some(token) = input.backend_client_token {
        if !token.trim().is_empty() {
            ysnc_core::credentials::set_secret(
                ysnc_core::credentials::BACKEND_CLIENT_TOKEN,
                token.trim(),
            )
            .map_err(map_err)?;
        }
    }
    store.app_settings().map_err(map_err)
}

#[tauri::command(async)]
fn list_tools() -> Result<Vec<ProtectedTool>, String> {
    open_store()?.list_tools().map_err(map_err)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomToolInput {
    name: String,
    process_name: String,
}

#[tauri::command(async)]
fn add_custom_tool(input: CustomToolInput) -> Result<ProtectedTool, String> {
    if input.name.trim().is_empty() || input.process_name.trim().is_empty() {
        return Err("Name and process name are required".into());
    }
    let tool = ProtectedTool {
        id: new_id(),
        name: input.name.trim().to_string(),
        process_names: vec![input.process_name.trim().to_string()],
        custom: true,
        match_kind: MatchKind::ProcessName,
    };
    let store = open_store()?;
    store.upsert_tool(&tool).map_err(map_err)?;
    Ok(tool)
}

#[tauri::command(async)]
fn remove_custom_tool(id: String) -> Result<(), String> {
    open_store()?.delete_custom_tool(&id).map_err(map_err)
}

#[tauri::command(async)]
fn list_audit() -> Result<Vec<AuditEvent>, String> {
    open_store()?.list_audit(200).map_err(map_err)
}

#[tauri::command(async)]
fn install_enforcer() -> Result<String, String> {
    let path = ysnc_core::startup::install_enforcer().map_err(map_err)?;
    ysnc_core::startup::spawn_enforcer().map_err(map_err)?;
    Ok(path.display().to_string())
}

#[tauri::command(async)]
fn uninstall_persistence() -> Result<(), String> {
    let store = open_store()?;
    if !store.locking_commitments().map_err(map_err)?.is_empty() {
        return Err(
            "Finish or override the active commitment before removing login persistence.".into(),
        );
    }
    if ysnc_core::tamper::is_active() {
        let message = if store.lock_mode() == ysnc_core::model::LockMode::Honor {
            "A tamper lock is active. Clear it from Home first."
        } else {
            "A tamper lock is active. Ask your person to approve clearing it first."
        };
        return Err(message.into());
    }
    ysnc_core::startup::uninstall_login_item().map_err(map_err)
}

#[tauri::command(async)]
fn end_recurring_rule(id: String) -> Result<(), String> {
    let store = open_store()?;
    let mut row = store.get_commitment(&id).map_err(map_err)?;
    if !row.is_template {
        return Err("Not a recurring rule".into());
    }
    // Keep today's instance; only stop future activations by deleting the template row
    // after recording the event. We mark the template expired so it is ignored.
    row.state = ysnc_core::model::CommitmentState::Expired;
    row.integrity = ysnc_core::integrity::sign_commitment(store.integrity_key(), &row);
    store.write_commitment(&row).map_err(map_err)?;
    store
        .audit(Some(&id), "recurring_ended", "")
        .map_err(map_err)?;
    Ok(())
}

#[tauri::command(async)]
fn list_templates() -> Result<Vec<Commitment>, String> {
    open_store()?.list_templates().map_err(map_err)
}

/// Ask an accountability contact to clear a tamper lock. Honor mode can clear
/// it locally via `clear_tamper` instead.
#[tauri::command(async)]
fn request_tamper_override(contact_id: String, reason: String) -> Result<String, String> {
    let store = open_store()?;
    ysnc_core::actions::request_tamper_override(&store, &contact_id, &reason).map_err(map_err)
}

#[tauri::command(async)]
fn clear_tamper() -> Result<(), String> {
    let store = open_store()?;
    clear_tamper_locally(&store).map_err(map_err)
}

/// Reports every way the backend setup can be wrong, before you need it to work.
#[tauri::command(async)]
fn test_backend_connection() -> Result<String, String> {
    let store = open_store()?;
    ysnc_core::backend::check_connection(&store).map_err(map_err)
}

#[tauri::command(async)]
fn contact_blocking_tasks(id: String) -> Result<Vec<String>, String> {
    open_store()?.contact_blocking_tasks(&id).map_err(map_err)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if let Ok(store) = open_store() {
        // The enforcer exempts our own executables by path, so it needs to know
        // where this one lives. Open first so an unsigned build can mirror the
        // integrity key to disk before the enforcer process starts and asks
        // the keychain of its own.
        if let Ok(exe) = std::env::current_exe() {
            let _ = store.set_setting("desktop_exe", &exe.to_string_lossy());
        }
    }
    let _ = ysnc_core::startup::spawn_enforcer();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_today,
            create_commitment,
            complete,
            override_request,
            list_history,
            list_contacts,
            save_contact,
            delete_contact,
            get_settings,
            save_settings,
            list_tools,
            add_custom_tool,
            remove_custom_tool,
            list_audit,
            install_enforcer,
            uninstall_persistence,
            end_recurring_rule,
            list_templates,
            request_tamper_override,
            clear_tamper,
            contact_blocking_tasks,
            test_backend_connection
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
