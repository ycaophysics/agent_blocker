use rusqlite::{params, Connection, OptionalExtension};

use crate::credentials;
use crate::error::{Error, Result};
use crate::integrity;
use crate::model::{
    default_protected_tools, new_id, AppSettings, AuditEvent, Commitment, CommitmentState, Contact,
    EvidenceKind, LockSnapshot, MatchKind, NewCommitment, ProtectedTool, Recurrence,
};
use crate::paths;
use crate::tamper::{self, TamperRecord};

/// What the enforcer needs to decide whether to keep coding agents locked.
#[derive(Debug, Clone)]
pub struct LockState {
    pub snapshot: LockSnapshot,
    pub tamper: Option<TamperRecord>,
}

impl LockState {
    pub fn locked(&self) -> bool {
        self.snapshot.locked
    }
}

/// Bumping this re-runs `migrate`, which is idempotent by construction.
const SCHEMA_VERSION: i64 = 2;

pub struct Store {
    pub conn: Connection,
    integrity_key: Vec<u8>,
    install_id: String,
}

impl Store {
    pub fn open() -> Result<Self> {
        let conn = Connection::open(paths::db_path()?)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode=WAL;
            PRAGMA foreign_keys=ON;
            PRAGMA busy_timeout=5000;
            ",
        )?;
        let mut store = Self {
            conn,
            integrity_key: credentials::load_or_create_integrity_key()?,
            install_id: String::new(),
        };
        store.migrate()?;
        store.install_id = store.load_or_create_install_id()?;
        Ok(store)
    }

    pub fn integrity_key(&self) -> &[u8] {
        &self.integrity_key
    }

    /// Random identity minted the first time this database is created. The lock
    /// file remembers it, so swapping in a different (or empty) database is
    /// visible even though the replacement has no rows to verify.
    pub fn install_id(&self) -> &str {
        &self.install_id
    }

    fn load_or_create_install_id(&self) -> Result<String> {
        let existing: Option<String> = self
            .conn
            .query_row("SELECT value FROM meta WHERE key = 'install_id'", [], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(value) = existing.filter(|v| !v.trim().is_empty()) {
            return Ok(value);
        }
        let value = new_id();
        self.conn.execute(
            "INSERT INTO meta(key, value) VALUES ('install_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![value],
        )?;
        Ok(value)
    }

    fn migrate(&self) -> Result<()> {
        // Schema work runs once per database, not on every open. The desktop
        // opens the store on every UI poll and the enforcer on every tick;
        // re-running the DDL and the signature scan each time made the two
        // processes fight over write locks.
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap_or(0);
        if version >= SCHEMA_VERSION {
            return Ok(());
        }
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS contacts (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                phone TEXT NOT NULL,
                is_group INTEGER NOT NULL DEFAULT 0,
                member_phones TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS commitments (
                id TEXT PRIMARY KEY,
                task TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                deadline TEXT,
                contact_id TEXT NOT NULL,
                evidence_kind TEXT NOT NULL DEFAULT 'none',
                evidence_value TEXT,
                recurrence TEXT NOT NULL DEFAULT 'none',
                is_template INTEGER NOT NULL DEFAULT 0,
                template_id TEXT,
                period_key TEXT,
                state TEXT NOT NULL,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                completion_declaration TEXT,
                sendblue_delivery_status TEXT,
                sendblue_message_handle TEXT,
                override_reason TEXT,
                override_code TEXT,
                override_approver TEXT,
                override_decided_at TEXT,
                override_signature TEXT,
                integrity TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS protected_tools (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                process_names TEXT NOT NULL,
                custom INTEGER NOT NULL DEFAULT 0,
                match_kind TEXT NOT NULL DEFAULT 'process_name'
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS audit_log (
                id TEXT PRIMARY KEY,
                commitment_id TEXT,
                event_type TEXT NOT NULL,
                payload TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS message_deliveries (
                commitment_id TEXT NOT NULL,
                purpose TEXT NOT NULL,
                number TEXT NOT NULL,
                status TEXT NOT NULL,
                message_handle TEXT,
                created_at TEXT NOT NULL,
                PRIMARY KEY (commitment_id, purpose, number)
            );
            "#,
        )?;
        // One instance per recurring period, enforced by the database rather than
        // by a check-then-insert that the desktop and the enforcer can race on.
        // Best effort: a database written by an older build may already hold
        // duplicates, and refusing to open it would be worse than the race.
        let _ = self.conn.execute_batch(
            "CREATE UNIQUE INDEX IF NOT EXISTS commitments_period_unique
             ON commitments(template_id, period_key)
             WHERE template_id IS NOT NULL AND period_key IS NOT NULL;",
        );
        self.seed_tools()?;
        self.seed_settings()?;
        self.upgrade_signatures()?;
        self.conn
            .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        Ok(())
    }

    /// Re-signs rows written by 0.1 with the current payload. Their old
    /// signatures still verify, so this is an upgrade rather than a rewrite of
    /// records we cannot vouch for; rows that verify under neither format are
    /// left alone for `integrity_failure` to report.
    fn upgrade_signatures(&self) -> Result<()> {
        let mut rows = self.list_templates()?;
        rows.extend(self.list_instances()?);
        for mut row in rows {
            if integrity::is_current_signature(&self.integrity_key, &row) {
                continue;
            }
            if integrity::verify_commitment(&self.integrity_key, &row).is_err() {
                continue;
            }
            row.integrity = integrity::sign_commitment(&self.integrity_key, &row);
            self.write_commitment(&row)?;
        }
        Ok(())
    }

    fn seed_tools(&self) -> Result<()> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM protected_tools", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }
        for tool in default_protected_tools() {
            self.upsert_tool(&tool)?;
        }
        Ok(())
    }

    fn seed_settings(&self) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO settings(key, value) VALUES ('display_name', '')",
            [],
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO settings(key, value) VALUES ('backend_url', 'http://127.0.0.1:8787')",
            [],
        )?;
        self.conn.execute(
            "INSERT OR IGNORE INTO settings(key, value) VALUES ('sendblue_from_number', '')",
            [],
        )?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<String> {
        let value = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        Ok(value)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn app_settings(&self) -> Result<AppSettings> {
        Ok(AppSettings {
            display_name: self.setting("display_name")?,
            backend_url: self.setting("backend_url")?,
            sendblue_from_number: self.setting("sendblue_from_number")?,
            sendblue_configured: credentials::has_secret(credentials::SENDBLUE_KEY_ID)
                && credentials::has_secret(credentials::SENDBLUE_SECRET),
            override_signing_secret_configured: credentials::has_secret(
                credentials::OVERRIDE_SIGNING_SECRET,
            ),
            backend_client_token_configured: credentials::has_secret(
                credentials::BACKEND_CLIENT_TOKEN,
            ),
            credential_storage: if credentials::uses_plaintext_fallback() {
                "this machine has no usable OS keychain, so secrets are files in the app data                  folder (owner-only on macOS and Linux)"
                    .to_string()
            } else {
                "OS keychain".to_string()
            },
            lock_mode: self.lock_mode(),
            lock_mode_chosen: self.lock_mode_chosen(),
        })
    }

    pub fn lock_mode(&self) -> crate::model::LockMode {
        match self.setting("lock_mode").unwrap_or_default().as_str() {
            "accountable" => crate::model::LockMode::Accountable,
            "honor" => crate::model::LockMode::Honor,
            _ if self.legacy_accountable() => crate::model::LockMode::Accountable,
            _ => crate::model::LockMode::Honor,
        }
    }

    pub fn lock_mode_chosen(&self) -> bool {
        matches!(
            self.setting("lock_mode").unwrap_or_default().as_str(),
            "honor" | "accountable"
        ) || self.legacy_accountable()
    }

    /// Installs from before lock modes existed, that already wired texts + the
    /// yes/no website, stay on the hard path so they are not silently weakened.
    fn legacy_accountable(&self) -> bool {
        credentials::has_secret(credentials::SENDBLUE_KEY_ID)
            && credentials::has_secret(credentials::SENDBLUE_SECRET)
            && credentials::has_secret(credentials::OVERRIDE_SIGNING_SECRET)
            && credentials::has_secret(credentials::BACKEND_CLIENT_TOKEN)
            && !self
                .setting("sendblue_from_number")
                .unwrap_or_default()
                .trim()
                .is_empty()
    }

    pub fn upsert_tool(&self, tool: &ProtectedTool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO protected_tools(id, name, process_names, custom, match_kind)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                process_names = excluded.process_names,
                custom = excluded.custom,
                match_kind = excluded.match_kind",
            params![
                tool.id,
                tool.name,
                serde_json::to_string(&tool.process_names)?,
                tool.custom as i64,
                tool.match_kind.as_str()
            ],
        )?;
        Ok(())
    }

    pub fn list_tools(&self) -> Result<Vec<ProtectedTool>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, process_names, custom, match_kind FROM protected_tools ORDER BY custom, name",
        )?;
        let rows = stmt.query_map([], |row| {
            let names: String = row.get(2)?;
            Ok(ProtectedTool {
                id: row.get(0)?,
                name: row.get(1)?,
                process_names: serde_json::from_str(&names).unwrap_or_default(),
                custom: row.get::<_, i64>(3)? != 0,
                match_kind: MatchKind::parse(&row.get::<_, String>(4)?),
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn delete_custom_tool(&self, id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM protected_tools WHERE id = ?1 AND custom = 1",
            params![id],
        )?;
        Ok(())
    }

    pub fn upsert_contact(&self, contact: &Contact) -> Result<()> {
        self.conn.execute(
            "INSERT INTO contacts(id, name, phone, is_group, member_phones)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                phone = excluded.phone,
                is_group = excluded.is_group,
                member_phones = excluded.member_phones",
            params![
                contact.id,
                contact.name,
                contact.phone,
                contact.is_group as i64,
                serde_json::to_string(&contact.member_phones)?
            ],
        )?;
        Ok(())
    }

    pub fn list_contacts(&self) -> Result<Vec<Contact>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, phone, is_group, member_phones FROM contacts ORDER BY name",
        )?;
        let rows = stmt.query_map([], |row| {
            let members: String = row.get(4)?;
            Ok(Contact {
                id: row.get(0)?,
                name: row.get(1)?,
                phone: row.get(2)?,
                is_group: row.get::<_, i64>(3)? != 0,
                member_phones: serde_json::from_str(&members).unwrap_or_default(),
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn get_contact(&self, id: &str) -> Result<Contact> {
        self.conn
            .query_row(
                "SELECT id, name, phone, is_group, member_phones FROM contacts WHERE id = ?1",
                params![id],
                |row| {
                    let members: String = row.get(4)?;
                    Ok(Contact {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        phone: row.get(2)?,
                        is_group: row.get::<_, i64>(3)? != 0,
                        member_phones: serde_json::from_str(&members).unwrap_or_default(),
                    })
                },
            )
            .map_err(|_| Error::msg("Accountability contact not found"))
    }

    /// Tasks that still need this contact: open commitments and live recurring
    /// rules. Messaging resolves the contact at send time, so deleting one out
    /// from under an open commitment would strand it locked forever.
    pub fn contact_blocking_tasks(&self, id: &str) -> Result<Vec<String>> {
        let mut blocking: Vec<String> = self
            .list_instances()?
            .into_iter()
            .filter(|row| row.contact_id == id && row.state.locks_coding_agents())
            .map(|row| row.task)
            .collect();
        blocking.extend(
            self.list_templates()?
                .into_iter()
                .filter(|row| row.contact_id == id && row.state == CommitmentState::Active)
                .map(|row| format!("{} (recurring)", row.task)),
        );
        Ok(blocking)
    }

    pub fn delete_contact(&self, id: &str) -> Result<()> {
        let blocking = self.contact_blocking_tasks(id)?;
        if !blocking.is_empty() {
            return Err(Error::msg(format!(
                "{} still needs this contact: {}. Close or override it first.",
                if blocking.len() == 1 {
                    "A commitment"
                } else {
                    "Commitments"
                },
                blocking.join("; ")
            )));
        }
        self.conn
            .execute("DELETE FROM contacts WHERE id = ?1", params![id])?;
        self.audit(None, "contact_deleted", id)?;
        Ok(())
    }

    pub fn insert_commitment(&self, mut row: Commitment) -> Result<Commitment> {
        row.integrity = integrity::sign_commitment(&self.integrity_key, &row);
        self.write_commitment(&row)?;
        Ok(row)
    }

    pub fn write_commitment(&self, row: &Commitment) -> Result<()> {
        self.conn.execute(
            "INSERT INTO commitments(
                id, task, description, deadline, contact_id, evidence_kind, evidence_value,
                recurrence, is_template, template_id, period_key, state, created_at, completed_at,
                completion_declaration, sendblue_delivery_status, sendblue_message_handle,
                override_reason, override_code, override_approver, override_decided_at,
                override_signature, integrity
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)
             ON CONFLICT(id) DO UPDATE SET
                task=excluded.task,
                description=excluded.description,
                deadline=excluded.deadline,
                contact_id=excluded.contact_id,
                evidence_kind=excluded.evidence_kind,
                evidence_value=excluded.evidence_value,
                recurrence=excluded.recurrence,
                is_template=excluded.is_template,
                template_id=excluded.template_id,
                period_key=excluded.period_key,
                state=excluded.state,
                created_at=excluded.created_at,
                completed_at=excluded.completed_at,
                completion_declaration=excluded.completion_declaration,
                sendblue_delivery_status=excluded.sendblue_delivery_status,
                sendblue_message_handle=excluded.sendblue_message_handle,
                override_reason=excluded.override_reason,
                override_code=excluded.override_code,
                override_approver=excluded.override_approver,
                override_decided_at=excluded.override_decided_at,
                override_signature=excluded.override_signature,
                integrity=excluded.integrity",
            params![
                row.id,
                row.task,
                row.description,
                row.deadline,
                row.contact_id,
                row.evidence_kind.as_str(),
                row.evidence_value,
                row.recurrence.as_str(),
                row.is_template as i64,
                row.template_id,
                row.period_key,
                row.state.as_str(),
                row.created_at,
                row.completed_at,
                row.completion_declaration,
                row.sendblue_delivery_status,
                row.sendblue_message_handle,
                row.override_reason,
                row.override_code,
                row.override_approver,
                row.override_decided_at,
                row.override_signature,
                row.integrity
            ],
        )?;
        Ok(())
    }

    fn map_commitment(row: &rusqlite::Row<'_>) -> rusqlite::Result<Commitment> {
        Ok(Commitment {
            id: row.get(0)?,
            task: row.get(1)?,
            description: row.get(2)?,
            deadline: row.get(3)?,
            contact_id: row.get(4)?,
            evidence_kind: EvidenceKind::parse(&row.get::<_, String>(5)?),
            evidence_value: row.get(6)?,
            recurrence: Recurrence::parse(&row.get::<_, String>(7)?),
            is_template: row.get::<_, i64>(8)? != 0,
            template_id: row.get(9)?,
            period_key: row.get(10)?,
            state: CommitmentState::parse(&row.get::<_, String>(11)?)
                .unwrap_or(CommitmentState::Active),
            created_at: row.get(12)?,
            completed_at: row.get(13)?,
            completion_declaration: row.get(14)?,
            sendblue_delivery_status: row.get(15)?,
            sendblue_message_handle: row.get(16)?,
            override_reason: row.get(17)?,
            override_code: row.get(18)?,
            override_approver: row.get(19)?,
            override_decided_at: row.get(20)?,
            override_signature: row.get(21)?,
            integrity: row.get(22)?,
        })
    }

    pub fn get_commitment(&self, id: &str) -> Result<Commitment> {
        self.conn
            .query_row(
                "SELECT id, task, description, deadline, contact_id, evidence_kind, evidence_value,
                        recurrence, is_template, template_id, period_key, state, created_at, completed_at,
                        completion_declaration, sendblue_delivery_status, sendblue_message_handle,
                        override_reason, override_code, override_approver, override_decided_at,
                        override_signature, integrity
                 FROM commitments WHERE id = ?1",
                params![id],
                Self::map_commitment,
            )
            .map_err(|_| Error::msg("Commitment not found"))
    }

    pub fn list_instances(&self) -> Result<Vec<Commitment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task, description, deadline, contact_id, evidence_kind, evidence_value,
                    recurrence, is_template, template_id, period_key, state, created_at, completed_at,
                    completion_declaration, sendblue_delivery_status, sendblue_message_handle,
                    override_reason, override_code, override_approver, override_decided_at,
                    override_signature, integrity
             FROM commitments WHERE is_template = 0 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], Self::map_commitment)?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn list_templates(&self) -> Result<Vec<Commitment>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, task, description, deadline, contact_id, evidence_kind, evidence_value,
                    recurrence, is_template, template_id, period_key, state, created_at, completed_at,
                    completion_declaration, sendblue_delivery_status, sendblue_message_handle,
                    override_reason, override_code, override_approver, override_decided_at,
                    override_signature, integrity
             FROM commitments WHERE is_template = 1 ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], Self::map_commitment)?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn locking_commitments(&self) -> Result<Vec<Commitment>> {
        Ok(self
            .list_instances()?
            .into_iter()
            .filter(|c| c.state.locks_coding_agents())
            .collect())
    }

    pub fn commitment_exists(&self, id: &str) -> Result<bool> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM commitments WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    /// Handle of a message already delivered to this recipient, if any. Group
    /// sends are not transactional, so a retry must not text people twice.
    pub fn delivered_to(
        &self,
        commitment_id: &str,
        purpose: &str,
        number: &str,
    ) -> Result<Option<String>> {
        let handle: Option<String> = self
            .conn
            .query_row(
                "SELECT COALESCE(message_handle, '') FROM message_deliveries
                 WHERE commitment_id = ?1 AND purpose = ?2 AND number = ?3 AND status = 'DELIVERED'",
                params![commitment_id, purpose, number],
                |r| r.get(0),
            )
            .optional()?;
        Ok(handle)
    }

    pub fn record_delivery(
        &self,
        commitment_id: &str,
        purpose: &str,
        number: &str,
        status: &str,
        message_handle: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO message_deliveries(
                commitment_id, purpose, number, status, message_handle, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(commitment_id, purpose, number) DO UPDATE SET
                status = excluded.status,
                message_handle = excluded.message_handle,
                created_at = excluded.created_at",
            params![
                commitment_id,
                purpose,
                number,
                status,
                message_handle,
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn instance_for_period(
        &self,
        template_id: &str,
        period_key: &str,
    ) -> Result<Option<String>> {
        let id = self
            .conn
            .query_row(
                "SELECT id FROM commitments WHERE template_id = ?1 AND period_key = ?2 LIMIT 1",
                params![template_id, period_key],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(id)
    }

    pub fn audit(
        &self,
        commitment_id: Option<&str>,
        event_type: &str,
        payload: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO audit_log(id, commitment_id, event_type, payload, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                new_id(),
                commitment_id,
                event_type,
                payload,
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    }

    pub fn list_audit(&self, limit: i64) -> Result<Vec<AuditEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, commitment_id, event_type, payload, created_at
             FROM audit_log ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |row| {
            Ok(AuditEvent {
                id: row.get(0)?,
                commitment_id: row.get(1)?,
                event_type: row.get(2)?,
                payload: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }

    pub fn create_from_input(&self, input: NewCommitment) -> Result<Commitment> {
        if input.task.trim().is_empty() {
            return Err(Error::msg("Task is required. The app will not invent one."));
        }
        if !self.lock_mode_chosen() {
            return Err(Error::msg(
                "In Setup, choose whether giving up needs a reply.",
            ));
        }
        if input.contact_id.trim().is_empty() {
            return Err(Error::msg("Pick who gets a text when you finish."));
        } else {
            let _ = self.get_contact(&input.contact_id)?;
        }
        let now = chrono::Local::now();
        if input.recurrence != Recurrence::None {
            let template = Commitment {
                id: new_id(),
                task: input.task.trim().to_string(),
                description: input.description.trim().to_string(),
                deadline: input.deadline.clone(),
                contact_id: input.contact_id.clone(),
                evidence_kind: input.evidence_kind,
                evidence_value: input.evidence_value.clone(),
                recurrence: input.recurrence,
                is_template: true,
                template_id: None,
                period_key: None,
                state: CommitmentState::Active,
                created_at: now.to_rfc3339(),
                completed_at: None,
                completion_declaration: None,
                sendblue_delivery_status: None,
                sendblue_message_handle: None,
                override_reason: None,
                override_code: None,
                override_approver: None,
                override_decided_at: None,
                override_signature: None,
                integrity: String::new(),
            };
            let template = self.insert_commitment(template)?;
            self.audit(Some(&template.id), "template_created", &input.task)?;
            if let Some(instance) = self.activate_template(&template, now)? {
                return Ok(instance);
            }
            return Ok(template);
        }
        let row = Commitment {
            id: new_id(),
            task: input.task.trim().to_string(),
            description: input.description.trim().to_string(),
            deadline: input.deadline,
            contact_id: input.contact_id,
            evidence_kind: input.evidence_kind,
            evidence_value: input.evidence_value,
            recurrence: Recurrence::None,
            is_template: false,
            template_id: None,
            period_key: None,
            state: CommitmentState::Active,
            created_at: now.to_rfc3339(),
            completed_at: None,
            completion_declaration: None,
            sendblue_delivery_status: None,
            sendblue_message_handle: None,
            override_reason: None,
            override_code: None,
            override_approver: None,
            override_decided_at: None,
            override_signature: None,
            integrity: String::new(),
        };
        let row = self.insert_commitment(row)?;
        self.audit(Some(&row.id), "created", &row.task)?;
        Ok(row)
    }

    pub fn activate_template(
        &self,
        template: &Commitment,
        now: chrono::DateTime<chrono::Local>,
    ) -> Result<Option<Commitment>> {
        let Some(period) = crate::recurrence::period_key(template.recurrence, now) else {
            return Ok(None);
        };
        if template.state != CommitmentState::Active {
            return Ok(None);
        }
        if self.instance_for_period(&template.id, &period)?.is_some() {
            return Ok(None);
        }
        let row = Commitment {
            id: new_id(),
            task: template.task.clone(),
            description: template.description.clone(),
            deadline: template.deadline.clone(),
            contact_id: template.contact_id.clone(),
            evidence_kind: template.evidence_kind,
            evidence_value: template.evidence_value.clone(),
            recurrence: template.recurrence,
            is_template: false,
            template_id: Some(template.id.clone()),
            period_key: Some(period.clone()),
            state: CommitmentState::Active,
            created_at: now.to_rfc3339(),
            completed_at: None,
            completion_declaration: None,
            sendblue_delivery_status: None,
            sendblue_message_handle: None,
            override_reason: None,
            override_code: None,
            override_approver: None,
            override_decided_at: None,
            override_signature: None,
            integrity: String::new(),
        };
        let row = match self.insert_commitment(row) {
            Ok(row) => row,
            // The unique index rejected it: the desktop and the enforcer both
            // reached this period at the same moment and the other one won.
            Err(Error::Database(rusqlite::Error::SqliteFailure(err, _)))
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                return Ok(None);
            }
            Err(err) => return Err(err),
        };
        self.audit(
            Some(&row.id),
            "recurring_activated",
            &format!("period={period}"),
        )?;
        Ok(Some(row))
    }

    /// First record whose contents no longer match its signature.
    pub fn integrity_failure(&self) -> Result<Option<String>> {
        let mut rows = self.list_templates()?;
        rows.extend(self.list_instances()?);
        for row in rows {
            if integrity::verify_commitment(&self.integrity_key, &row).is_err() {
                return Ok(Some(format!(
                    "The record for \"{}\" was edited outside the app.",
                    row.task
                )));
            }
        }
        Ok(None)
    }

    pub fn expire_overdue(&self) -> Result<()> {
        let now = chrono::Local::now();
        for mut row in self.locking_commitments()? {
            let Some(deadline) = &row.deadline else {
                continue;
            };
            let parsed = chrono::DateTime::parse_from_rfc3339(deadline)
                .ok()
                .or_else(|| {
                    chrono::NaiveDateTime::parse_from_str(deadline, "%Y-%m-%dT%H:%M")
                        .ok()
                        .and_then(|naive| naive.and_local_timezone(chrono::Local).single())
                        .map(|dt| dt.fixed_offset())
                });
            if let Some(deadline_dt) = parsed {
                if deadline_dt < now.fixed_offset() && row.state == CommitmentState::Active {
                    row.state = CommitmentState::Expired;
                    row.integrity = integrity::sign_commitment(&self.integrity_key, &row);
                    self.write_commitment(&row)?;
                    self.audit(Some(&row.id), "expired", deadline)?;
                }
            }
        }
        Ok(())
    }

    /// Reasons to distrust the local state. Deleting the database, swapping in
    /// another one, or hand-editing the lock file all land here rather than
    /// quietly producing an unlocked snapshot.
    /// Returns the reasons to distrust local state, plus the previous snapshot
    /// when it was readable.
    fn tamper_reasons(&self) -> Result<(Vec<String>, Option<LockSnapshot>)> {
        let mut reasons = Vec::new();
        let mut previous_snapshot = None;
        if let Some(reason) = self.integrity_failure()? {
            reasons.push(reason);
        }
        match crate::lockfile::read_lock(&self.integrity_key) {
            Err(_) => {
                // The lock file is written atomically, so one retry rules out a
                // read that raced with a write before we call it tampering.
                std::thread::sleep(std::time::Duration::from_millis(120));
                if crate::lockfile::read_lock(&self.integrity_key).is_err() {
                    reasons.push("The lock file was edited or replaced.".to_string());
                }
            }
            Ok(Some(previous)) => {
                previous_snapshot = Some(previous.clone());
                if !previous.install_id.is_empty() && previous.install_id != self.install_id {
                    reasons.push(
                        "The commitment database was replaced with a different one.".to_string(),
                    );
                } else if previous.locked {
                    let missing = previous
                        .locking_ids
                        .iter()
                        .filter(|id| !self.commitment_exists(id).unwrap_or(true))
                        .count();
                    if missing > 0 {
                        reasons.push(format!(
                            "{missing} locked commitment record(s) were deleted from the database."
                        ));
                    }
                }
            }
            Ok(None) => {}
        }
        Ok((reasons, previous_snapshot))
    }

    /// Recomputes the lock, records tampering, and rewrites the lock file.
    /// Every caller that changes commitment state ends here.
    pub fn evaluate_lock(&self) -> Result<LockState> {
        let (reasons, previous) = self.tamper_reasons()?;
        let tamper = if reasons.is_empty() {
            tamper::read(&self.integrity_key)?
        } else {
            let reason = reasons.join(" ");
            let first_time = !tamper::is_active();
            let record = tamper::record(&self.integrity_key, &reason, &self.install_id)?;
            if first_time {
                self.audit(None, "tamper_detected", &reason)?;
            }
            Some(record)
        };

        let locking = self.locking_commitments()?;
        let mut tasks: Vec<String> = locking.iter().map(|c| c.task.clone()).collect();
        if let Some(record) = &tamper {
            tasks.push(format!("Tamper detected: {}", record.reason));
        }
        let mut snapshot = LockSnapshot {
            locked: tamper.is_some() || !locking.is_empty(),
            tasks,
            updated_at: chrono::Utc::now().to_rfc3339(),
            install_id: self.install_id.clone(),
            locking_ids: locking.iter().map(|c| c.id.clone()).collect(),
            tamper: tamper.is_some(),
        };
        // Only write when the state actually changed. The desktop and the
        // enforcer both evaluate constantly, and rewriting an identical file
        // several times a second only makes each one read a file the other is
        // replacing. The timestamp alone is not a change.
        match previous {
            Some(previous) if previous.same_state(&snapshot) => {
                snapshot.updated_at = previous.updated_at;
            }
            _ => crate::lockfile::write_lock(&self.integrity_key, &snapshot)?,
        }
        Ok(LockState { snapshot, tamper })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{commitment, contact, TestEnv};

    fn db_files(env: &TestEnv) -> Vec<std::path::PathBuf> {
        ["ysnc.db", "ysnc.db-wal", "ysnc.db-shm"]
            .iter()
            .map(|name| env.dir.join(name))
            .collect()
    }

    #[test]
    fn deleting_the_database_keeps_the_lock() {
        let env = TestEnv::new();
        {
            let store = env.open();
            contact(&store);
            commitment(&store);
            assert!(store.evaluate_lock().unwrap().locked());
        }
        for path in db_files(&env) {
            let _ = std::fs::remove_file(path);
        }

        // A replacement database has no rows left to fail verification, which is
        // exactly why the lock file remembers which database it belonged to.
        let store = env.open();
        assert!(store.locking_commitments().unwrap().is_empty());
        let state = store.evaluate_lock().unwrap();
        assert!(
            state.locked(),
            "an empty replacement database must stay locked"
        );
        let record = state.tamper.expect("tamper recorded");
        assert!(record.reason.contains("replaced"));
        assert!(crate::lockfile::fail_closed_locked(store.integrity_key()));
    }

    #[test]
    fn deleting_a_locked_row_keeps_the_lock() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        let row = commitment(&store);
        assert!(store.evaluate_lock().unwrap().locked());

        store
            .conn
            .execute("DELETE FROM commitments WHERE id = ?1", params![row.id])
            .unwrap();

        let state = store.evaluate_lock().unwrap();
        assert!(state.locked());
        let reason = state.tamper.unwrap().reason;
        assert!(reason.contains("deleted"), "unexpected reason: {reason}");
    }

    #[test]
    fn editing_a_row_keeps_the_lock() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        let row = commitment(&store);
        store
            .conn
            .execute(
                "UPDATE commitments SET state = 'COMPLETED' WHERE id = ?1",
                params![row.id],
            )
            .unwrap();

        let state = store.evaluate_lock().unwrap();
        assert!(state.locked(), "a hand-edited state must not unlock");
        assert!(state.tamper.is_some());
    }

    #[test]
    fn evidence_is_covered_by_the_signature() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        let row = commitment(&store);
        store
            .conn
            .execute(
                "UPDATE commitments SET evidence_value = 'made up' WHERE id = ?1",
                params![row.id],
            )
            .unwrap();
        assert!(store.integrity_failure().unwrap().is_some());
    }

    #[test]
    fn a_clean_database_does_not_report_tampering() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        let row = commitment(&store);
        assert!(store.evaluate_lock().unwrap().tamper.is_none());
        assert!(store.evaluate_lock().unwrap().tamper.is_none());

        // Closing a commitment the normal way removes it from the lock without
        // looking like a deleted row.
        let mut row = store.get_commitment(&row.id).unwrap();
        row.state = CommitmentState::Completed;
        row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
        store.write_commitment(&row).unwrap();
        let state = store.evaluate_lock().unwrap();
        assert!(!state.locked());
        assert!(state.tamper.is_none());
    }

    #[test]
    fn a_contact_in_use_cannot_be_deleted() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        let row = commitment(&store);

        let err = store.delete_contact("c1").unwrap_err().to_string();
        assert!(err.contains("Send 5 cold emails"));
        assert!(store.get_contact("c1").is_ok());

        let mut row = store.get_commitment(&row.id).unwrap();
        row.state = CommitmentState::Completed;
        row.integrity = integrity::sign_commitment(store.integrity_key(), &row);
        store.write_commitment(&row).unwrap();
        store.delete_contact("c1").unwrap();
        assert!(store.get_contact("c1").is_err());
    }

    #[test]
    fn a_row_signed_by_the_previous_version_is_upgraded_not_flagged() {
        let env = TestEnv::new();
        let row = {
            let store = env.open();
            contact(&store);
            let row = commitment(&store);
            // Re-sign the way 0.1 did, then close the store.
            let legacy = integrity::sign(
                store.integrity_key(),
                &integrity::commitment_payload_v1(&row),
            );
            store
                .conn
                .execute(
                    "UPDATE commitments SET integrity = ?1 WHERE id = ?2",
                    params![legacy, row.id],
                )
                .unwrap();
            // 0.1 never stamped a schema version, so its databases read as 0.
            store
                .conn
                .execute_batch("PRAGMA user_version = 0;")
                .unwrap();
            row
        };

        let store = env.open();
        assert!(
            store.integrity_failure().unwrap().is_none(),
            "upgrading must not look like tampering"
        );
        let upgraded = store.get_commitment(&row.id).unwrap();
        assert!(integrity::is_current_signature(
            store.integrity_key(),
            &upgraded
        ));
        assert!(store.evaluate_lock().unwrap().tamper.is_none());
    }

    #[test]
    fn one_recurring_instance_per_period() {
        let env = TestEnv::new();
        let store = env.open();
        contact(&store);
        crate::testutil::choose_honor(&store);
        let created = store
            .create_from_input(NewCommitment {
                task: "Gym".into(),
                description: String::new(),
                deadline: None,
                contact_id: "c1".into(),
                evidence_kind: EvidenceKind::None,
                evidence_value: None,
                recurrence: Recurrence::Morning,
            })
            .unwrap();
        let template = store
            .list_templates()
            .unwrap()
            .into_iter()
            .find(|t| t.task == "Gym")
            .expect("template stored");
        assert_eq!(created.template_id.as_deref(), Some(template.id.as_str()));

        let now = chrono::Local::now();
        assert!(store.activate_template(&template, now).unwrap().is_none());
        assert_eq!(
            store
                .list_instances()
                .unwrap()
                .iter()
                .filter(|row| row.task == "Gym")
                .count(),
            1
        );
    }

    #[test]
    fn a_fresh_install_has_not_chosen_a_lock_mode() {
        let env = TestEnv::new();
        let store = env.open();
        let settings = store.app_settings().unwrap();
        assert_eq!(settings.lock_mode, crate::model::LockMode::Honor);
        assert!(!settings.lock_mode_chosen);
        let err = store
            .create_from_input(NewCommitment {
                task: "Gym".into(),
                description: String::new(),
                deadline: None,
                contact_id: String::new(),
                evidence_kind: EvidenceKind::None,
                evidence_value: None,
                recurrence: Recurrence::None,
            })
            .unwrap_err();
        assert!(err.to_string().contains("giving up needs a reply"));
    }

    #[test]
    fn a_fully_wired_install_stays_accountable() {
        let env = TestEnv::new();
        let store = env.open();
        crate::credentials::set_secret(crate::credentials::SENDBLUE_KEY_ID, "key").unwrap();
        crate::credentials::set_secret(crate::credentials::SENDBLUE_SECRET, "secret").unwrap();
        crate::credentials::set_secret(crate::credentials::OVERRIDE_SIGNING_SECRET, "sign").unwrap();
        crate::credentials::set_secret(crate::credentials::BACKEND_CLIENT_TOKEN, "token").unwrap();
        store.set_setting("sendblue_from_number", "+15555550123").unwrap();
        assert_eq!(store.lock_mode(), crate::model::LockMode::Accountable);
        assert!(store.lock_mode_chosen());
    }
}
