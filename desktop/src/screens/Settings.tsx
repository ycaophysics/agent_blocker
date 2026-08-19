import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { AppSettings, Contact, ProtectedTool, Commitment } from "../types";

export function SettingsScreen() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [tools, setTools] = useState<ProtectedTool[]>([]);
  const [templates, setTemplates] = useState<Commitment[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [name, setName] = useState("");
  const [phone, setPhone] = useState("");
  const [toolName, setToolName] = useState("");
  const [processName, setProcessName] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [apiSecret, setApiSecret] = useState("");
  const [signing, setSigning] = useState("");
  const [clientToken, setClientToken] = useState("");
  const [testing, setTesting] = useState(false);
  const [loadError, setLoadError] = useState("");

  async function load() {
    setLoadError("");
    const [s, c, t, r] = await Promise.all([
      api.settings(),
      api.contacts(),
      api.tools(),
      api.templates(),
    ]);
    setSettings(s);
    setContacts(c);
    setTools(t);
    setTemplates(r.filter((row) => row.state === "ACTIVE"));
  }

  useEffect(() => {
    load().catch((err) => setLoadError(String(err)));
  }, []);

  async function saveSettings(e: FormEvent) {
    e.preventDefault();
    if (!settings) return;
    setError("");
    try {
      const next = await api.saveSettings({
        displayName: settings.displayName,
        backendUrl: settings.backendUrl,
        sendblueFromNumber: settings.sendblueFromNumber,
        sendblueApiKeyId: apiKey || undefined,
        sendblueApiSecret: apiSecret || undefined,
        overrideSigningSecret: signing || undefined,
        backendClientToken: clientToken || undefined,
      });
      setSettings(next);
      setApiKey("");
      setApiSecret("");
      setSigning("");
      setClientToken("");
      setNotice(`Settings saved. Credentials are stored in the ${next.credentialStorage}.`);
    } catch (err) {
      setError(String(err));
    }
  }

  async function addContact(e: FormEvent) {
    e.preventDefault();
    try {
      await api.saveContact({
        name,
        phone,
        isGroup: false,
        memberPhones: [],
      });
      setName("");
      setPhone("");
      await load();
    } catch (err) {
      setError(String(err));
    }
  }

  async function testConnection() {
    setTesting(true);
    setError("");
    setNotice("");
    try {
      setNotice(await api.testBackendConnection());
    } catch (err) {
      setError(String(err));
    } finally {
      setTesting(false);
    }
  }

  async function removeContact(id: string, contactName: string) {
    setError("");
    setNotice("");
    try {
      const blocking = await api.contactBlockingTasks(id);
      if (blocking.length > 0) {
        setError(
          `${contactName} is the accountability contact for: ${blocking.join("; ")}. ` +
            "Close or override those first."
        );
        return;
      }
      if (!window.confirm(`Remove ${contactName}?`)) return;
      await api.deleteContact(id);
      await load();
    } catch (err) {
      setError(String(err));
    }
  }

  async function addTool(e: FormEvent) {
    e.preventDefault();
    try {
      await api.addTool(toolName, processName);
      setToolName("");
      setProcessName("");
      await load();
    } catch (err) {
      setError(String(err));
    }
  }

  if (!settings) {
    return loadError ? (
      <section>
        <p className="error">Settings could not be loaded: {loadError}</p>
        <button
          className="primary"
          onClick={() => load().catch((err) => setLoadError(String(err)))}
        >
          Try again
        </button>
      </section>
    ) : (
      <p className="muted">Loading…</p>
    );
  }

  return (
    <section className="stack">
      <h1>Settings</h1>
      {loadError && <p className="error">{loadError}</p>}
      {error && <p className="error">{error}</p>}
      {notice && <p className="ok">{notice}</p>}

      <form className="stack card" onSubmit={saveSettings}>
        <h2>Identity and Sendblue</h2>
        <label>
          Your name (used in messages)
          <input
            value={settings.displayName}
            onChange={(e) => setSettings({ ...settings, displayName: e.target.value })}
            placeholder="Yuxuan"
          />
        </label>
        <label>
          Backend URL
          <input
            value={settings.backendUrl}
            onChange={(e) => setSettings({ ...settings, backendUrl: e.target.value })}
          />
        </label>
        <label>
          Sendblue from-number (E.164)
          <input
            value={settings.sendblueFromNumber}
            onChange={(e) =>
              setSettings({ ...settings, sendblueFromNumber: e.target.value })
            }
            placeholder="+15551234567"
          />
        </label>
        <label>
          Sendblue API key id {settings.sendblueConfigured ? "(saved)" : ""}
          <input
            type="password"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            placeholder="Leave blank to keep existing"
            autoComplete="off"
          />
        </label>
        <label>
          Sendblue API secret
          <input
            type="password"
            value={apiSecret}
            onChange={(e) => setApiSecret(e.target.value)}
            placeholder="Leave blank to keep existing"
            autoComplete="off"
          />
        </label>
        <label>
          Override signing secret {settings.overrideSigningSecretConfigured ? "(saved)" : ""}
          <input
            type="password"
            value={signing}
            onChange={(e) => setSigning(e.target.value)}
            placeholder="Must match backend OVERRIDE_SIGNING_SECRET"
            autoComplete="off"
          />
        </label>
        <label>
          Backend client token {settings.backendClientTokenConfigured ? "(saved)" : ""}
          <input
            type="password"
            value={clientToken}
            onChange={(e) => setClientToken(e.target.value)}
            placeholder="Must match backend CLIENT_API_TOKEN"
            autoComplete="off"
          />
        </label>
        <p className="muted">Credential storage: {settings.credentialStorage}.</p>
        <div className="actions">
          <button className="primary">Save</button>
          <button type="button" disabled={testing} onClick={testConnection}>
            {testing ? "Testing…" : "Test backend connection"}
          </button>
        </div>
        <p className="muted">
          Save first, then test. The test checks the URL, the client token and that the signing
          secret matches — a mismatched secret would otherwise only show up while you are locked
          out waiting for an approval.
        </p>
      </form>

      <form className="stack card" onSubmit={addContact}>
        <h2>Accountability contacts</h2>
        <label>
          Name
          <input value={name} onChange={(e) => setName(e.target.value)} required />
        </label>
        <label>
          Phone (E.164)
          <input
            value={phone}
            onChange={(e) => setPhone(e.target.value)}
            placeholder="+15551234567"
            required
          />
        </label>
        <button className="primary">Add contact</button>
        <ul>
          {contacts.map((c) => (
            <li key={c.id} className="row">
              <span>
                {c.name} · {c.phone}
              </span>
              <button type="button" onClick={() => removeContact(c.id, c.name)}>
                Remove
              </button>
            </li>
          ))}
        </ul>
      </form>

      <div className="card stack">
        <h2>Protected tools</h2>
        <p className="muted">
          All listed coding agents are locked while a commitment is active. Add custom
          executables if needed.
        </p>
        <ul>
          {tools.map((t) => (
            <li key={t.id} className="row">
              <span>
                {t.name} · {t.processNames.join(", ")}
              </span>
              {t.custom && (
                <button type="button" onClick={() => api.removeTool(t.id).then(load)}>
                  Remove
                </button>
              )}
            </li>
          ))}
        </ul>
        <form className="stack" onSubmit={addTool}>
          <label>
            Custom tool name
            <input value={toolName} onChange={(e) => setToolName(e.target.value)} />
          </label>
          <label>
            Process name (for example notepad.exe)
            <input value={processName} onChange={(e) => setProcessName(e.target.value)} />
          </label>
          <button className="primary">Add executable</button>
        </form>
      </div>

      <div className="card stack">
        <h2>Background enforcer</h2>
        <p className="muted">
          The lock lives in a background process. Closing this window does not unlock coding
          tools. Uninstall is allowed only when nothing is locked.
        </p>
        <div className="actions">
          <button
            className="primary"
            type="button"
            onClick={() =>
              api
                .installEnforcer()
                .then((path) => setNotice(`Enforcer installed: ${path}`))
                .catch((err) => setError(String(err)))
            }
          >
            Install login persistence
          </button>
          <button
            type="button"
            onClick={() =>
              api
                .uninstallPersistence()
                .then(() => setNotice("Login item removed."))
                .catch((err) => setError(String(err)))
            }
          >
            Remove login item
          </button>
        </div>
      </div>

      {templates.length > 0 && (
        <div className="card stack">
          <h2>Recurring rules</h2>
          {templates.map((row) => (
            <div key={row.id} className="row">
              <span>
                {row.task} · {row.recurrence}
              </span>
              <button type="button" onClick={() => api.endRule(row.id).then(load)}>
                End rule
              </button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
