export function formatWhen(iso: string | null | undefined): string {
  if (!iso) return "";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString();
}

export function formatError(err: unknown): string {
  const text = String(err ?? "Something failed").replace(/^Error:\s*/, "");
  return friendlyError(text);
}

function friendlyError(text: string): string {
  if (/could not reach|error sending|timed out|dns|connect/i.test(text)) {
    return "Can't reach that website. Check the address, and that Railway (or Fly) is running.";
  }
  if (/not this backend|not the override backend/i.test(text)) {
    return "That address loaded, but it isn't this app's yes/no website. Use the link Railway shows under Networking.";
  }
  if (/refuses to work|placeholders|configured/i.test(text)) {
    return "The website is up, but a password is missing there. Add all of the variables from the setup checklist.";
  }
  if (/rejected the client token|CLIENT_API_TOKEN/i.test(text)) {
    return "The app password doesn't match. Copy CLIENT_API_TOKEN from Railway into this app.";
  }
  if (/signing secret does not match|OVERRIDE_SIGNING_SECRET/i.test(text)) {
    return "The approval password doesn't match. Copy OVERRIDE_SIGNING_SECRET from Railway into this app.";
  }
  if (/signing secret is not set/i.test(text)) {
    return "Paste the approval password (OVERRIDE_SIGNING_SECRET) here, then try again.";
  }
  return text;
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
