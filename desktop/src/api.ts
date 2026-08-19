import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  AuditEvent,
  Commitment,
  Contact,
  LockMode,
  NewCommitmentInput,
  ProtectedTool,
  TodaySnapshot,
} from "./types";

export const api = {
  today: () => invoke<TodaySnapshot>("get_today"),
  createCommitment: (input: NewCommitmentInput) =>
    invoke<Commitment>("create_commitment", { input }),
  complete: (id: string, evidence?: string | null) =>
    invoke<Commitment>("complete", { id, evidence: evidence || null }),
  requestOverride: (id: string, reason: string) =>
    invoke<Commitment>("override_request", { id, reason }),
  history: () => invoke<Commitment[]>("list_history"),
  contacts: () => invoke<Contact[]>("list_contacts"),
  saveContact: (input: {
    id?: string;
    name: string;
    phone: string;
    isGroup: boolean;
    memberPhones: string[];
  }) => invoke<Contact>("save_contact", { input }),
  deleteContact: (id: string) => invoke<void>("delete_contact", { id }),
  contactBlockingTasks: (id: string) =>
    invoke<string[]>("contact_blocking_tasks", { id }),
  settings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (input: {
    displayName: string;
    backendUrl: string;
    sendblueFromNumber: string;
    sendblueApiKeyId?: string;
    sendblueApiSecret?: string;
    overrideSigningSecret?: string;
    backendClientToken?: string;
    lockMode?: LockMode;
  }) => invoke<AppSettings>("save_settings", { input }),
  tools: () => invoke<ProtectedTool[]>("list_tools"),
  addTool: (name: string, processName: string) =>
    invoke<ProtectedTool>("add_custom_tool", { input: { name, processName } }),
  removeTool: (id: string) => invoke<void>("remove_custom_tool", { id }),
  audit: () => invoke<AuditEvent[]>("list_audit"),
  installEnforcer: () => invoke<string>("install_enforcer"),
  uninstallPersistence: () => invoke<void>("uninstall_persistence"),
  templates: () => invoke<Commitment[]>("list_templates"),
  endRule: (id: string) => invoke<void>("end_recurring_rule", { id }),
  testBackendConnection: () => invoke<string>("test_backend_connection"),
  requestTamperOverride: (contactId: string, reason: string) =>
    invoke<string>("request_tamper_override", { contactId, reason }),
  clearTamper: () => invoke<void>("clear_tamper"),
};
