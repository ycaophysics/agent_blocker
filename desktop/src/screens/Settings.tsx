import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { AppSettings, Contact, LockMode, ProtectedTool, Commitment } from "../types";
import { Field } from "@/components/field";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { formatError } from "@/lib/format";
import { isAccountable } from "@/lib/setup";
import { cn } from "@/lib/utils";

export function SettingsScreen({ onChanged }: { onChanged?: () => void }) {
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
  const [pendingDelete, setPendingDelete] = useState<Contact | null>(null);
  const [pendingHonor, setPendingHonor] = useState(false);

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
    onChanged?.();
  }

  useEffect(() => {
    load().catch((err) => setLoadError(formatError(err)));
  }, []);

  async function saveSettings(e: FormEvent) {
    e.preventDefault();
    if (!settings) return;
    setError("");
    setNotice("");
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
      setNotice(`Saved. Credentials are in the ${next.credentialStorage}.`);
      onChanged?.();
    } catch (err) {
      setError(formatError(err));
    }
  }

  async function saveLockMode(mode: LockMode) {
    if (!settings) return;
    setError("");
    setNotice("");
    try {
      const next = await api.saveSettings({
        displayName: settings.displayName,
        backendUrl: settings.backendUrl,
        sendblueFromNumber: settings.sendblueFromNumber,
        lockMode: mode,
      });
      setSettings(next);
      setPendingHonor(false);
      setNotice(
        mode === "honor"
          ? "You can give up without waiting for a reply. Finishing a task still texts them."
          : "Giving up stays locked until they text yes. Finish Setup if the website is missing.",
      );
      onChanged?.();
    } catch (err) {
      setError(formatError(err));
      setPendingHonor(false);
    }
  }

  async function addContact(e: FormEvent) {
    e.preventDefault();
    setError("");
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
      setError(formatError(err));
    }
  }

  async function testConnection() {
    setTesting(true);
    setError("");
    setNotice("");
    try {
      setNotice(await api.testBackendConnection());
    } catch (err) {
      setError(formatError(err));
    } finally {
      setTesting(false);
    }
  }

  async function confirmRemoveContact() {
    if (!pendingDelete) return;
    setError("");
    setNotice("");
    try {
      const blocking = await api.contactBlockingTasks(pendingDelete.id);
      if (blocking.length > 0) {
        setError(
          `${pendingDelete.name} is the accountability contact for: ${blocking.join("; ")}. Close or override those first.`,
        );
        setPendingDelete(null);
        return;
      }
      await api.deleteContact(pendingDelete.id);
      setPendingDelete(null);
      await load();
    } catch (err) {
      setError(formatError(err));
      setPendingDelete(null);
    }
  }

  async function addTool(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      await api.addTool(toolName, processName);
      setToolName("");
      setProcessName("");
      await load();
    } catch (err) {
      setError(formatError(err));
    }
  }

  if (!settings) {
    return loadError ? (
      <Alert variant="destructive">
        <AlertTitle>Settings could not load</AlertTitle>
        <AlertDescription>{loadError}</AlertDescription>
        <Button className="mt-3" size="lg" onClick={() => load().catch((err) => setLoadError(formatError(err)))}>
          Try again
        </Button>
      </Alert>
    ) : (
      <p className="text-muted-foreground">Loading…</p>
    );
  }

  return (
    <section className="grid gap-6">
      <div>
        <h1 className="text-3xl font-medium tracking-tight">Settings</h1>
        <p className="mt-1 text-sm text-muted-foreground">Change how you unlock, and what you entered during setup.</p>
      </div>
      {loadError && (
        <Alert variant="destructive">
          <AlertTitle>Refresh failed</AlertTitle>
          <AlertDescription>{loadError}</AlertDescription>
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertTitle>Could not save</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      {notice && (
        <Alert>
          <AlertTitle>Saved</AlertTitle>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      )}

      <Tabs defaultValue="you">
        <TabsList variant="line" className="w-full justify-start">
          <TabsTrigger value="you">You</TabsTrigger>
          <TabsTrigger value="service">Texts{isAccountable(settings) ? " & website" : ""}</TabsTrigger>
          <TabsTrigger value="contacts">People</TabsTrigger>
          <TabsTrigger value="tools">Blocked apps</TabsTrigger>
          <TabsTrigger value="enforcer">Stay locked</TabsTrigger>
        </TabsList>

        <TabsContent value="you" className="mt-4">
          <form className="grid max-w-xl gap-4" onSubmit={saveSettings}>
            <Field id="display-name" label="Your name" hint="Shown in the text when you finish.">
              <Input
                id="display-name"
                className="h-10"
                value={settings.displayName}
                onChange={(e) => setSettings({ ...settings, displayName: e.target.value })}
              />
            </Field>
            <Button size="lg">Save name</Button>
          </form>
          <div className="mt-8 grid max-w-xl gap-3">
            <p className="text-sm font-medium">If you give up</p>
            <button
              type="button"
              onClick={() => {
                if (settings.lockMode !== "honor") setPendingHonor(true);
              }}
              className={cn(
                "rounded-lg border px-5 py-4 text-left",
                settings.lockMode === "honor"
                  ? "border-primary bg-primary text-primary-foreground"
                  : "border-border hover:bg-muted/40",
              )}
            >
              <p className="font-medium">I can give up without a reply</p>
              <p
                className={cn(
                  "mt-1 text-sm leading-relaxed",
                  settings.lockMode === "honor" ? "text-primary-foreground/80" : "text-muted-foreground",
                )}
              >
                They still get a text when you finish, and if you give up. They do not have to reply.
              </p>
            </button>
            <button
              type="button"
              onClick={() => {
                if (settings.lockMode !== "accountable") void saveLockMode("accountable");
              }}
              className={cn(
                "rounded-lg border px-5 py-4 text-left",
                settings.lockMode === "accountable"
                  ? "border-primary bg-primary text-primary-foreground"
                  : "border-border hover:bg-muted/40",
              )}
            >
              <p className="font-medium">They have to reply yes if I give up</p>
              <p
                className={cn(
                  "mt-1 text-sm leading-relaxed",
                  settings.lockMode === "accountable"
                    ? "text-primary-foreground/80"
                    : "text-muted-foreground",
                )}
              >
                They still get a text when you finish. If you don’t, they have to text yes.
              </p>
            </button>
          </div>
        </TabsContent>

        <TabsContent value="service" className="mt-4">
          <form className="grid max-w-xl gap-4" onSubmit={saveSettings}>
            <p className="text-sm leading-relaxed text-muted-foreground">
              Every finished task texts your person through Sendblue.
              {isAccountable(settings)
                ? " If you give up, their yes/no is stored on a website you don’t control."
                : " If you give up, they still get the override text, then you unlock — they do not have to reply."}
            </p>
            {isAccountable(settings) && (
              <Field
                id="backend-url"
                label="Yes/no website address"
                hint="The public https:// link from Railway. Not this computer."
              >
                <Input
                  id="backend-url"
                  className="h-10"
                  value={settings.backendUrl}
                  onChange={(e) => setSettings({ ...settings, backendUrl: e.target.value })}
                />
              </Field>
            )}
            <Field id="from-number" label="Number texts come from" hint="Your Sendblue number, like +1 555 123 4567">
              <Input
                id="from-number"
                className="h-10"
                value={settings.sendblueFromNumber}
                onChange={(e) => setSettings({ ...settings, sendblueFromNumber: e.target.value })}
                placeholder="+1 555 123 4567"
              />
            </Field>
            <Field
              id="api-key"
              label="Sendblue key"
              hint={settings.sendblueConfigured ? "Already saved. Leave blank to keep it." : undefined}
            >
              <Input
                id="api-key"
                className="h-10"
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                autoComplete="off"
              />
            </Field>
            <Field id="api-secret" label="Sendblue password">
              <Input
                id="api-secret"
                className="h-10"
                type="password"
                value={apiSecret}
                onChange={(e) => setApiSecret(e.target.value)}
                autoComplete="off"
              />
            </Field>
            {isAccountable(settings) && (
              <>
                <Field
                  id="signing"
                  label="Approval password"
                  hint={
                    settings.overrideSigningSecretConfigured
                      ? "Already saved. Leave blank to keep it."
                      : "Same value as OVERRIDE_SIGNING_SECRET on Railway."
                  }
                >
                  <Input
                    id="signing"
                    className="h-10"
                    type="password"
                    value={signing}
                    onChange={(e) => setSigning(e.target.value)}
                    autoComplete="off"
                  />
                </Field>
                <Field
                  id="client-token"
                  label="App password"
                  hint={
                    settings.backendClientTokenConfigured
                      ? "Already saved. Leave blank to keep it."
                      : "Same value as CLIENT_API_TOKEN on Railway."
                  }
                >
                  <Input
                    id="client-token"
                    className="h-10"
                    type="password"
                    value={clientToken}
                    onChange={(e) => setClientToken(e.target.value)}
                    autoComplete="off"
                  />
                </Field>
              </>
            )}
            <p className="text-sm text-muted-foreground">Saved in {settings.credentialStorage}.</p>
            <div className="flex flex-wrap gap-2">
              <Button size="lg" className="h-11">
                Save
              </Button>
              {isAccountable(settings) && (
                <Button type="button" size="lg" className="h-11" variant="outline" disabled={testing} onClick={testConnection}>
                  {testing ? "Checking…" : "Check that it works"}
                </Button>
              )}
            </div>
          </form>
        </TabsContent>

        <TabsContent value="contacts" className="mt-4 grid max-w-xl gap-4">
          <p className="text-sm text-muted-foreground">
            They get a text whenever you finish a task.
          </p>
          <form className="grid gap-4" onSubmit={addContact}>
            <Field id="contact-name" label="Name">
              <Input id="contact-name" className="h-10" value={name} onChange={(e) => setName(e.target.value)} required />
            </Field>
            <Field id="contact-phone" label="Phone" hint="Any common format.">
              <Input
                id="contact-phone"
                className="h-10 font-mono"
                value={phone}
                onChange={(e) => setPhone(e.target.value)}
                placeholder="+1 555 555 0123"
                required
              />
            </Field>
            <Button size="lg">Add contact</Button>
          </form>
          <ul>
            {contacts.map((c) => (
              <li key={c.id} className="flex items-center justify-between gap-3 border-b border-border py-3">
                <span>
                  {c.name} <span className="font-mono text-sm text-muted-foreground">{c.phone}</span>
                </span>
                <Button type="button" variant="outline" onClick={() => setPendingDelete(c)}>
                  Remove
                </Button>
              </li>
            ))}
          </ul>
        </TabsContent>

        <TabsContent value="tools" className="mt-4 grid max-w-xl gap-4">
          <p className="text-sm text-muted-foreground">
            Listed agents are killed while a commitment is active. Add a harmless executable to test.
          </p>
          <ul>
            {tools.map((t) => (
              <li key={t.id} className="flex items-center justify-between gap-3 border-b border-border py-3">
                <span>
                  {t.name}{" "}
                  <span className="font-mono text-sm text-muted-foreground">{t.processNames.join(", ")}</span>
                </span>
                {t.custom && (
                  <Button type="button" variant="outline" onClick={() => api.removeTool(t.id).then(load)}>
                    Remove
                  </Button>
                )}
              </li>
            ))}
          </ul>
          <form className="grid gap-4" onSubmit={addTool}>
            <Field id="tool-name" label="Custom tool name">
              <Input id="tool-name" className="h-10" value={toolName} onChange={(e) => setToolName(e.target.value)} />
            </Field>
            <Field id="process-name" label="Process name" hint="Example: notepad.exe">
              <Input
                id="process-name"
                className="h-10 font-mono"
                value={processName}
                onChange={(e) => setProcessName(e.target.value)}
              />
            </Field>
            <Button size="lg">Add executable</Button>
          </form>
          {templates.length > 0 && (
            <div className="grid gap-2">
              <h2 className="text-base font-medium">Recurring rules</h2>
              {templates.map((row) => (
                <div key={row.id} className="flex items-center justify-between gap-3 border-b border-border py-3">
                  <span>
                    {row.task} · {row.recurrence}
                  </span>
                  <Button type="button" variant="outline" onClick={() => api.endRule(row.id).then(load)}>
                    End rule
                  </Button>
                </div>
              ))}
            </div>
          )}
        </TabsContent>

        <TabsContent value="enforcer" className="mt-4 grid max-w-xl gap-4">
          <p className="text-sm text-muted-foreground">
            The lock lives in a background process. Uninstall is allowed only while nothing is locked.
          </p>
          <div className="flex flex-wrap gap-2">
            <Button
              size="lg"
              type="button"
              onClick={() =>
                api
                  .installEnforcer()
                  .then((path) => setNotice(`Background lock installed: ${path}`))
                  .catch((err) => setError(formatError(err)))
              }
            >
              Install login persistence
            </Button>
            <Button
              size="lg"
              type="button"
              variant="outline"
              onClick={() =>
                api
                  .uninstallPersistence()
                  .then(() => setNotice("Login item removed."))
                  .catch((err) => setError(formatError(err)))
              }
            >
              Remove login item
            </Button>
          </div>
        </TabsContent>
      </Tabs>

      <AlertDialog open={pendingDelete !== null} onOpenChange={(open) => !open && setPendingDelete(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Remove {pendingDelete?.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              Contacts still named on an open commitment cannot be removed.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Keep contact</AlertDialogCancel>
            <AlertDialogAction onClick={confirmRemoveContact}>Remove</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <AlertDialog open={pendingHonor} onOpenChange={(open) => !open && setPendingHonor(false)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Give up without a reply?</AlertDialogTitle>
            <AlertDialogDescription>
              Finishing a task still texts them. If you give up, they still get the override text,
              then you unlock without their yes.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Keep it hard</AlertDialogCancel>
            <AlertDialogAction onClick={() => void saveLockMode("honor")}>
              I can give up without a reply
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </section>
  );
}
