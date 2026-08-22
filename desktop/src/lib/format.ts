import type { Messages } from "@/i18n/en";

export function formatWhen(iso: string | null | undefined, locale?: string): string {
  if (!iso) return "";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return locale ? date.toLocaleString(locale) : date.toLocaleString();
}

export function formatError(err: unknown, t?: Messages): string {
  const text = String(err ?? t?.errors.fallback ?? "Something failed").replace(/^Error:\s*/, "");
  return friendlyError(text, t);
}

function friendlyError(text: string, t?: Messages): string {
  if (/could not reach|error sending|timed out|dns|connect/i.test(text)) {
    return t?.errors.unreachable ?? "Can't reach that website. Check the address, and that Railway (or Fly) is running.";
  }
  if (/not this backend|not the override backend/i.test(text)) {
    return t?.errors.wrongBackend
      ?? "That address loaded, but it isn't this app's yes/no website. Use the link Railway shows under Networking.";
  }
  if (/refuses to work|placeholders/i.test(text)) {
    return t?.errors.missingPassword
      ?? "The website is up, but a password is missing there. Add all of the variables from the setup checklist.";
  }
  if (/rejected the client token|CLIENT_API_TOKEN/i.test(text)) {
    return t?.errors.clientToken
      ?? "The app password doesn't match. Copy CLIENT_API_TOKEN from Railway into this app.";
  }
  if (/signing secret does not match|OVERRIDE_SIGNING_SECRET/i.test(text)) {
    return t?.errors.signingMismatch
      ?? "The approval password doesn't match. Copy OVERRIDE_SIGNING_SECRET from Railway into this app.";
  }
  if (/signing secret is not set/i.test(text)) {
    return t?.errors.signingMissing
      ?? "Paste the approval password (OVERRIDE_SIGNING_SECRET) here, then try again.";
  }
  return t ? localizeRuntime(text, t) : text;
}

export function credentialKind(storage: string): "keychain" | "files" {
  return /no usable OS keychain|app data folder/i.test(storage) ? "files" : "keychain";
}

export function localizeRuntime(text: string, t: Messages): string {
  if (!text) return text;
  const sentences = text.split(/(?<=\.)\s+/);
  if (sentences.length > 1) {
    return sentences.map((part) => localizeRuntime(part, t)).join(" ");
  }

  let working = text.trim();
  let recurring = false;
  if (working.endsWith(" (recurring)")) {
    recurring = true;
    working = working.slice(0, -" (recurring)".length);
  }

  const tamper = working.match(/^Tamper detected:\s*(.*)$/);
  if (tamper) {
    working = t.runtime.tamperDetected(localizeRuntime(tamper[1], t));
    return recurring ? t.runtime.recurring(working) : working;
  }

  if (working === "OS keychain") working = t.runtime.osKeychain;
  else if (working.includes("this machine has no usable OS keychain")) working = t.runtime.fileFallback;
  else if (working.startsWith("Connected. Backend is configured")) working = t.runtime.connected;
  else if (working === "The lock file was edited or replaced.") working = t.runtime.tamperLockEdited;
  else if (working === "The commitment database was replaced with a different one.") {
    working = t.runtime.tamperDbReplaced;
  } else if (working === "The tamper record itself was edited or corrupted.") {
    working = t.runtime.tamperRecordEdited;
  } else {
    const record = working.match(/^The record for "(.+)" was edited outside the app\.$/);
    const deleted = working.match(
      /^(\d+) locked commitment record\(s\) were deleted from the database\.$/,
    );
    if (record) working = t.runtime.recordEdited(record[1]);
    else if (deleted) working = t.runtime.recordsDeleted(deleted[1]);
  }

  return recurring ? t.runtime.recurring(working) : working;
}

export function randomSecret(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

export async function openExternal(url: string): Promise<void> {
  try {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } catch {
    window.open(url, "_blank", "noopener");
  }
}

export function webhookUrl(backendUrl: string): string {
  return `${backendUrl.replace(/\/+$/, "")}/webhooks/sendblue`;
}
