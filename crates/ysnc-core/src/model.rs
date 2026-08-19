use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const APP_NAME: &str = "You Shall Not Code";
pub const ENFORCER_LABEL: &str = "com.youshallnotcode.enforcer";
pub const WINDOWS_STARTUP_VALUE: &str = "YouShallNotCodeEnforcer";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CommitmentState {
    Active,
    CompletionSubmitted,
    Completed,
    OverrideRequested,
    OverrideApproved,
    OverrideDenied,
    Expired,
}

impl CommitmentState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::CompletionSubmitted => "COMPLETION_SUBMITTED",
            Self::Completed => "COMPLETED",
            Self::OverrideRequested => "OVERRIDE_REQUESTED",
            Self::OverrideApproved => "OVERRIDE_APPROVED",
            Self::OverrideDenied => "OVERRIDE_DENIED",
            Self::Expired => "EXPIRED",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ACTIVE" => Some(Self::Active),
            "COMPLETION_SUBMITTED" => Some(Self::CompletionSubmitted),
            "COMPLETED" => Some(Self::Completed),
            "OVERRIDE_REQUESTED" => Some(Self::OverrideRequested),
            "OVERRIDE_APPROVED" => Some(Self::OverrideApproved),
            "OVERRIDE_DENIED" => Some(Self::OverrideDenied),
            "EXPIRED" => Some(Self::Expired),
            _ => None,
        }
    }

    pub fn locks_coding_agents(self) -> bool {
        matches!(
            self,
            Self::Active
                | Self::CompletionSubmitted
                | Self::OverrideRequested
                | Self::OverrideDenied
                | Self::Expired
        )
    }

    pub fn history_kind(self) -> HistoryKind {
        match self {
            Self::OverrideApproved => HistoryKind::Overridden,
            Self::Completed => HistoryKind::Completed,
            _ => HistoryKind::Open,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HistoryKind {
    Completed,
    Overridden,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recurrence {
    None,
    Weekday,
    Morning,
}

impl Recurrence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Weekday => "weekday",
            Self::Morning => "morning",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "weekday" => Self::Weekday,
            "morning" => Self::Morning,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    None,
    Screenshot,
    Note,
    Url,
    File,
    Numeric,
}

impl EvidenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Screenshot => "screenshot",
            Self::Note => "note",
            Self::Url => "url",
            Self::File => "file",
            Self::Numeric => "numeric",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "screenshot" => Self::Screenshot,
            "note" => Self::Note,
            "url" => Self::Url,
            "file" => Self::File,
            "numeric" => Self::Numeric,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Commitment {
    pub id: String,
    pub task: String,
    pub description: String,
    pub deadline: Option<String>,
    pub contact_id: String,
    pub evidence_kind: EvidenceKind,
    pub evidence_value: Option<String>,
    pub recurrence: Recurrence,
    pub is_template: bool,
    pub template_id: Option<String>,
    pub period_key: Option<String>,
    pub state: CommitmentState,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub completion_declaration: Option<String>,
    pub sendblue_delivery_status: Option<String>,
    pub sendblue_message_handle: Option<String>,
    pub override_reason: Option<String>,
    pub override_code: Option<String>,
    pub override_approver: Option<String>,
    pub override_decided_at: Option<String>,
    pub override_signature: Option<String>,
    pub integrity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCommitment {
    pub task: String,
    pub description: String,
    pub deadline: Option<String>,
    pub contact_id: String,
    pub evidence_kind: EvidenceKind,
    pub evidence_value: Option<String>,
    pub recurrence: Recurrence,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub phone: String,
    pub is_group: bool,
    pub member_phones: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectedTool {
    pub id: String,
    pub name: String,
    pub process_names: Vec<String>,
    pub custom: bool,
    pub match_kind: MatchKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchKind {
    /// Match the process / executable basename only (GUI apps).
    ProcessName,
    /// Match the invoked CLI token, including python -m / npx wrappers.
    Cli,
}

impl MatchKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProcessName => "process_name",
            Self::Cli => "cli",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "cli" => Self::Cli,
            _ => Self::ProcessName,
        }
    }
}

/// How hard giving up is.
///
/// Completing a task always texts the designated person, then unlocks when
/// that text is accepted. Honor: giving up also texts them the override notice,
/// then unlocks — nobody has to reply. Accountable: giving up stays locked
/// until they text yes, recorded on a website you do not control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LockMode {
    Honor,
    Accountable,
}

impl LockMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Honor => "honor",
            Self::Accountable => "accountable",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "honor" => Some(Self::Honor),
            "accountable" => Some(Self::Accountable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub display_name: String,
    pub backend_url: String,
    pub sendblue_from_number: String,
    pub sendblue_configured: bool,
    pub override_signing_secret_configured: bool,
    pub backend_client_token_configured: bool,
    /// Human-readable description of where credentials really live.
    pub credential_storage: String,
    pub lock_mode: LockMode,
    /// False until the user picks a mode (or a pre-mode install already had
    /// the hard path fully configured).
    pub lock_mode_chosen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEvent {
    pub id: String,
    pub commitment_id: Option<String>,
    pub event_type: String,
    pub payload: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockSnapshot {
    pub locked: bool,
    pub tasks: Vec<String>,
    pub updated_at: String,
    /// Identity of the database this snapshot was taken from. A different value
    /// on the next read means the database was swapped out.
    #[serde(default)]
    pub install_id: String,
    /// Commitments that were holding the lock. If one of these disappears from
    /// the database entirely, rows were deleted rather than completed.
    #[serde(default)]
    pub locking_ids: Vec<String>,
    #[serde(default)]
    pub tamper: bool,
}

impl LockSnapshot {
    /// Same lock decision, ignoring when it was recorded.
    pub fn same_state(&self, other: &Self) -> bool {
        self.locked == other.locked
            && self.tamper == other.tamper
            && self.install_id == other.install_id
            && self.tasks == other.tasks
            && self.locking_ids == other.locking_ids
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodaySnapshot {
    pub locked: bool,
    pub commitments: Vec<Commitment>,
    pub enforcer_running: bool,
    pub tamper_detected: bool,
    /// Why the records are considered tampered with, and the id to quote when
    /// asking an accountability contact to clear it.
    pub tamper: Option<crate::tamper::TamperRecord>,
    pub tamper_override_requested: bool,
    /// Set when the enforcer could not be started; the UI must not claim the
    /// lock is being enforced when it is not.
    pub enforcer_error: Option<String>,
    /// Override requests that have not reached the approval backend yet.
    pub unregistered_overrides: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryReceipt {
    pub provider: String,
    pub message_handle: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverrideDecision {
    pub commitment_id: String,
    pub approved: bool,
    pub approver: String,
    pub decided_at: String,
    pub signature: String,
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn default_protected_tools() -> Vec<ProtectedTool> {
    vec![
        tool(
            "codex",
            "OpenAI Codex CLI",
            &["codex"],
            MatchKind::Cli,
            false,
        ),
        tool("claude", "Claude Code", &["claude"], MatchKind::Cli, false),
        tool(
            "cursor",
            "Cursor",
            &["Cursor", "Cursor.exe", "Cursor Helper"],
            MatchKind::ProcessName,
            false,
        ),
        tool(
            "windsurf",
            "Windsurf",
            &["Windsurf", "Windsurf.exe", "Windsurf Helper"],
            MatchKind::ProcessName,
            false,
        ),
        tool("gemini", "Gemini CLI", &["gemini"], MatchKind::Cli, false),
        tool("aider", "Aider", &["aider"], MatchKind::Cli, false),
    ]
}

fn tool(
    id: &str,
    name: &str,
    process_names: &[&str],
    match_kind: MatchKind,
    custom: bool,
) -> ProtectedTool {
    ProtectedTool {
        id: id.to_string(),
        name: name.to_string(),
        process_names: process_names.iter().map(|s| s.to_string()).collect(),
        custom,
        match_kind,
    }
}
