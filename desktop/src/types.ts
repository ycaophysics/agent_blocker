export type CommitmentState =
  | "ACTIVE"
  | "COMPLETION_SUBMITTED"
  | "COMPLETED"
  | "OVERRIDE_REQUESTED"
  | "OVERRIDE_APPROVED"
  | "OVERRIDE_DENIED"
  | "EXPIRED";

export type Recurrence = "none" | "weekday" | "morning";
export type EvidenceKind = "none" | "screenshot" | "note" | "url" | "file" | "numeric";
export type LockMode = "honor" | "accountable";

export interface Commitment {
  id: string;
  task: string;
  description: string;
  deadline: string | null;
  contactId: string;
  evidenceKind: EvidenceKind;
  evidenceValue: string | null;
  recurrence: Recurrence;
  isTemplate: boolean;
  templateId: string | null;
  periodKey: string | null;
  state: CommitmentState;
  createdAt: string;
  completedAt: string | null;
  completionDeclaration: string | null;
  sendblueDeliveryStatus: string | null;
  sendblueMessageHandle: string | null;
  overrideReason: string | null;
  overrideCode: string | null;
  overrideApprover: string | null;
  overrideDecidedAt: string | null;
  overrideSignature: string | null;
  integrity: string;
}

export interface Contact {
  id: string;
  name: string;
  phone: string;
  isGroup: boolean;
  memberPhones: string[];
}

export interface AppSettings {
  displayName: string;
  backendUrl: string;
  sendblueFromNumber: string;
  sendblueConfigured: boolean;
  overrideSigningSecretConfigured: boolean;
  backendClientTokenConfigured: boolean;
  credentialStorage: string;
  lockMode: LockMode;
  lockModeChosen: boolean;
}

export interface TamperRecord {
  id: string;
  reason: string;
  detectedAt: string;
  installId: string;
}

export interface TodaySnapshot {
  locked: boolean;
  commitments: Commitment[];
  enforcerRunning: boolean;
  tamperDetected: boolean;
  tamper: TamperRecord | null;
  tamperOverrideRequested: boolean;
  enforcerError: string | null;
  unregisteredOverrides: string[];
}

export interface ProtectedTool {
  id: string;
  name: string;
  processNames: string[];
  custom: boolean;
  matchKind: "process_name" | "cli";
}

export interface AuditEvent {
  id: string;
  commitmentId: string | null;
  eventType: string;
  payload: string;
  createdAt: string;
}

export interface NewCommitmentInput {
  task: string;
  description: string;
  deadline: string | null;
  contactId: string;
  evidenceKind: EvidenceKind;
  evidenceValue: string | null;
  recurrence: Recurrence;
}
