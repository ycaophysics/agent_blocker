// No console window: this runs in the background for the whole session, and a
// black window flashing on every launch is how the first build announced itself.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use notify_rust::Notification;
use sysinfo::{ProcessesToUpdate, System};
use ysnc_core::actions::apply_decision;
use ysnc_core::db::Store;
use ysnc_core::lockfile;
use ysnc_core::protected::{self, ProcessInfo};

fn main() {
    let _ = ysnc_core::startup::install_enforcer();
    let mut sys = System::new();
    let mut last_notice: HashMap<String, Instant> = HashMap::new();
    let mut last_recurrence = Instant::now() - Duration::from_secs(60);
    let mut last_poll = Instant::now() - Duration::from_secs(5);
    let mut last_heartbeat = None;
    // Opened once: re-running the migration every 750ms fought with the desktop
    // for write locks and made the window feel frozen.
    let mut store = Store::open().ok();
    // Opening the store reads the integrity key, so a failed open is a keychain
    // question. Retrying it at loop speed asks that question faster than anyone
    // can answer it.
    let mut next_open = Instant::now();

    loop {
        let _ = ysnc_core::startup::touch_heartbeat(&mut last_heartbeat);
        if store.is_none() && Instant::now() >= next_open {
            match Store::open() {
                Ok(open) => store = Some(open),
                Err(err) => {
                    eprintln!("enforcer could not open its store: {err}");
                    next_open = Instant::now() + Duration::from_secs(30);
                }
            }
        }
        if let Some(open) = &store {
            if let Err(err) = tick(
                open,
                &mut sys,
                &mut last_notice,
                &mut last_recurrence,
                &mut last_poll,
            ) {
                eprintln!("enforcer tick failed: {err}");
                // The database may have been swapped underneath us; the next
                // open re-reads it and the lock file catches the tampering.
                store = None;
            }
        }
        thread::sleep(Duration::from_millis(750));
    }
}

fn tick(
    store: &Store,
    sys: &mut System,
    last_notice: &mut HashMap<String, Instant>,
    last_recurrence: &mut Instant,
    last_poll: &mut Instant,
) -> ysnc_core::Result<()> {
    store.expire_overdue()?;

    if last_recurrence.elapsed() > Duration::from_secs(30) {
        let now = chrono::Local::now();
        for template in store.list_templates()? {
            if template.state == ysnc_core::model::CommitmentState::Active {
                let _ = store.activate_template(&template, now);
            }
        }
        *last_recurrence = Instant::now();
    }

    if last_poll.elapsed() > Duration::from_secs(3) {
        if let Ok(decisions) = ysnc_core::backend::poll_decisions(store) {
            for decision in decisions {
                let _ = apply_decision(store, &decision);
            }
        }
        *last_poll = Instant::now();
    }

    // Fail closed: a deleted database, a swapped database or an edited lock file
    // all resolve to "locked" here rather than to an empty, unlocked snapshot.
    let state = store.evaluate_lock()?;
    if let Some(record) = &state.tamper {
        maybe_send_tamper(store, &record.id, &record.reason);
    }
    let locked = state.locked() || lockfile::fail_closed_locked(store.integrity_key());
    if !locked {
        return Ok(());
    }

    let tools = store.list_tools()?;
    let own_paths = own_paths(store);
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let self_pid = sysinfo::get_current_pid().ok();

    for (pid, process) in sys.processes() {
        if Some(*pid) == self_pid {
            continue;
        }
        let info = ProcessInfo {
            pid: pid.as_u32(),
            name: os(process.name()),
            exe: process.exe().map(|p| p.to_path_buf()),
            cmd: process
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy().into_owned())
                .collect(),
        };
        let Some(tool_name) = protected::matches_protected(&info, &tools, &own_paths) else {
            continue;
        };
        let killed = process.kill();
        let _ = store.audit(
            None,
            "blocked_launch",
            &format!("pid={} tool={tool_name} killed={killed}", info.pid),
        );
        maybe_notify(last_notice, &tool_name, &state.snapshot.tasks);
    }
    Ok(())
}

fn own_paths(store: &Store) -> Vec<PathBuf> {
    let desktop = store.setting("desktop_exe").unwrap_or_default();
    ysnc_core::startup::own_process_paths(Some(desktop.as_str()))
}

fn maybe_notify(last_notice: &mut HashMap<String, Instant>, tool_name: &str, tasks: &[String]) {
    let now = Instant::now();
    if let Some(prev) = last_notice.get(tool_name) {
        if now.duration_since(*prev) < Duration::from_secs(45) {
            return;
        }
    }
    last_notice.insert(tool_name.to_string(), now);
    let task = tasks
        .first()
        .cloned()
        .unwrap_or_else(|| "your commitment".into());
    let body = format!("Complete first:\n{task}");
    let _ = Notification::new()
        .summary("CODING LOCKED")
        .body(&body)
        .appname("You Shall Not Code")
        .timeout(10_000)
        .show();
}

/// One alert per tamper record, remembered in the database so a restart does not
/// re-text the contact.
fn maybe_send_tamper(store: &Store, record_id: &str, detail: &str) {
    const SENT_KEY: &str = "tamper_alert_sent_for";
    if store.setting(SENT_KEY).unwrap_or_default() == record_id {
        return;
    }
    let Ok(settings) = store.app_settings() else {
        return;
    };
    if settings.display_name.is_empty() {
        return;
    }
    let Ok(contacts) = store.list_contacts() else {
        return;
    };
    let Some(contact) = contacts.first() else {
        return;
    };
    if let Ok(provider) = ysnc_core::messaging::load_sendblue() {
        use ysnc_core::messaging::MessagingProvider;
        let body = ysnc_core::messaging::tamper_alert_body(&settings.display_name, detail);
        let mut sent = false;
        for number in std::iter::once(contact.phone.clone()).chain(contact.member_phones.clone()) {
            sent |= provider
                .send_text(&settings.sendblue_from_number, &number, &body, None)
                .is_ok();
        }
        if sent {
            let _ = store.set_setting(SENT_KEY, record_id);
            let _ = store.audit(None, "tamper_alert_sent", record_id);
        }
    }
}

fn os(value: &OsStr) -> String {
    value.to_string_lossy().into_owned()
}
