import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { AppSettings, Contact, LockMode, ProtectedTool, Commitment, Recurrence } from "../types";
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
import { credentialKind, formatError, localizeRuntime } from "@/lib/format";
import { isAccountable } from "@/lib/setup";
import { cn } from "@/lib/utils";
import { useI18n } from "@/i18n";

export function SettingsScreen({ onChanged }: { onChanged?: () => void }) {
  const { t } = useI18n();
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
    const [s, c, nextTools, r] = await Promise.all([
      api.settings(),
      api.contacts(),
      api.tools(),
      api.templates(),
    ]);
    setSettings(s);
    setContacts(c);
    setTools(nextTools);
    setTemplates(r.filter((row) => row.state === "ACTIVE"));
    onChanged?.();
  }

  useEffect(() => {
    load().catch((err) => setLoadError(formatError(err, t)));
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
      setNotice(t.settings.savedCredentials(credentialKind(next.credentialStorage)));
      onChanged?.();
    } catch (err) {
      setError(formatError(err, t));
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
      setNotice(mode === "honor" ? t.settings.switchedHonor : t.settings.switchedAccountable);
      onChanged?.();
    } catch (err) {
      setError(formatError(err, t));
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
      setError(formatError(err, t));
    }
  }

  async function testConnection() {
    setTesting(true);
    setError("");
    setNotice("");
    try {
      setNotice(localizeRuntime(await api.testBackendConnection(), t));
    } catch (err) {
      setError(formatError(err, t));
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
          t.settings.contactBlocking(
            pendingDelete.name,
            blocking.map((task) => localizeRuntime(task, t)).join("; "),
          ),
        );
        setPendingDelete(null);
        return;
      }
      await api.deleteContact(pendingDelete.id);
      setPendingDelete(null);
      await load();
    } catch (err) {
      setError(formatError(err, t));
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
      setError(formatError(err, t));
    }
  }

  if (!settings) {
    return loadError ? (
      <Alert variant="destructive">
        <AlertTitle>{t.settings.loadFailed}</AlertTitle>
        <AlertDescription>{loadError}</AlertDescription>
        <Button className="mt-3" size="lg" onClick={() => load().catch((err) => setLoadError(formatError(err, t)))}>
          {t.common.tryAgain}
        </Button>
      </Alert>
    ) : (
      <p className="text-muted-foreground">{t.common.loading}</p>
    );
  }

  return (
    <section className="grid gap-6">
      <div>
        <h1 className="text-3xl font-medium tracking-tight">{t.settings.title}</h1>
        <p className="mt-1 text-sm text-muted-foreground">{t.settings.intro}</p>
      </div>
      {loadError && (
        <Alert variant="destructive">
          <AlertTitle>{t.settings.refreshFailed}</AlertTitle>
          <AlertDescription>{loadError}</AlertDescription>
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertTitle>{t.settings.saveFailed}</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      {notice && (
        <Alert>
          <AlertTitle>{t.common.saved}</AlertTitle>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      )}

      <Tabs defaultValue="you">
        <TabsList variant="line" className="w-full justify-start">
          <TabsTrigger value="you">{t.settings.tabYou}</TabsTrigger>
          <TabsTrigger value="service">
            {isAccountable(settings) ? t.settings.tabServiceAccountable : t.settings.tabService}
          </TabsTrigger>
          <TabsTrigger value="contacts">{t.settings.tabPeople}</TabsTrigger>
          <TabsTrigger value="tools">{t.settings.tabTools}</TabsTrigger>
          <TabsTrigger value="enforcer">{t.settings.tabEnforcer}</TabsTrigger>
        </TabsList>

        <TabsContent value="you" className="mt-4">
          <form className="grid max-w-xl gap-4" onSubmit={saveSettings}>
            <Field id="display-name" label={t.settings.yourName} hint={t.settings.yourNameHint}>
              <Input
                id="display-name"
                className="h-10"
                value={settings.displayName}
                onChange={(e) => setSettings({ ...settings, displayName: e.target.value })}
              />
            </Field>
            <Button size="lg">{t.settings.saveName}</Button>
          </form>
          <div className="mt-8 grid max-w-xl gap-3">
            <p className="text-sm font-medium">{t.settings.ifGiveUp}</p>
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
              <p className="font-medium">{t.settings.honorTitle}</p>
              <p
                className={cn(
                  "mt-1 text-sm leading-relaxed",
                  settings.lockMode === "honor" ? "text-primary-foreground/80" : "text-muted-foreground",
                )}
              >
                {t.settings.honorBody}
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
              <p className="font-medium">{t.settings.accountableTitle}</p>
              <p
                className={cn(
                  "mt-1 text-sm leading-relaxed",
                  settings.lockMode === "accountable"
                    ? "text-primary-foreground/80"
                    : "text-muted-foreground",
                )}
              >
                {t.settings.accountableBody}
              </p>
            </button>
          </div>
        </TabsContent>

        <TabsContent value="service" className="mt-4">
          <form className="grid max-w-xl gap-4" onSubmit={saveSettings}>
            <p className="text-sm leading-relaxed text-muted-foreground">
              {isAccountable(settings) ? t.settings.serviceAccountable : t.settings.serviceHonor}
            </p>
            {isAccountable(settings) && (
              <Field
                id="backend-url"
                label={t.settings.backendUrl}
                hint={t.settings.backendUrlHint}
              >
                <Input
                  id="backend-url"
                  className="h-10"
                  value={settings.backendUrl}
                  onChange={(e) => setSettings({ ...settings, backendUrl: e.target.value })}
                />
              </Field>
            )}
            <Field id="from-number" label={t.settings.fromNumber} hint={t.settings.fromNumberHint}>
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
              label={t.settings.sendblueKey}
              hint={settings.sendblueConfigured ? t.common.alreadySaved : undefined}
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
            <Field id="api-secret" label={t.settings.sendbluePassword}>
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
                  label={t.settings.approvalPassword}
                  hint={
                    settings.overrideSigningSecretConfigured
                      ? t.common.alreadySaved
                      : t.settings.approvalPasswordHint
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
                  label={t.settings.appPassword}
                  hint={
                    settings.backendClientTokenConfigured
                      ? t.common.alreadySaved
                      : t.settings.appPasswordHint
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
            <p className="text-sm text-muted-foreground">
              {t.settings.savedIn(credentialKind(settings.credentialStorage))}
            </p>
            <div className="flex flex-wrap gap-2">
              <Button size="lg" className="h-11">
                {t.settings.save}
              </Button>
              {isAccountable(settings) && (
                <Button type="button" size="lg" className="h-11" variant="outline" disabled={testing} onClick={testConnection}>
                  {testing ? t.common.checking : t.settings.checkWorks}
                </Button>
              )}
            </div>
          </form>
        </TabsContent>

        <TabsContent value="contacts" className="mt-4 grid max-w-xl gap-4">
          <p className="text-sm text-muted-foreground">
            {t.settings.peopleIntro}
          </p>
          <form className="grid gap-4" onSubmit={addContact}>
            <Field id="contact-name" label={t.settings.name}>
              <Input id="contact-name" className="h-10" value={name} onChange={(e) => setName(e.target.value)} required />
            </Field>
            <Field id="contact-phone" label={t.settings.phone} hint={t.settings.phoneHint}>
              <Input
                id="contact-phone"
                className="h-10 font-mono"
                value={phone}
                onChange={(e) => setPhone(e.target.value)}
                placeholder="+1 555 555 0123"
                required
              />
            </Field>
            <Button size="lg">{t.settings.addContact}</Button>
          </form>
          <ul>
            {contacts.map((c) => (
              <li key={c.id} className="flex items-center justify-between gap-3 border-b border-border py-3">
                <span>
                  {c.name} <span className="font-mono text-sm text-muted-foreground">{c.phone}</span>
                </span>
                <Button type="button" variant="outline" onClick={() => setPendingDelete(c)}>
                  {t.settings.remove}
                </Button>
              </li>
            ))}
          </ul>
        </TabsContent>

        <TabsContent value="tools" className="mt-4 grid max-w-xl gap-4">
          <p className="text-sm text-muted-foreground">
            {t.settings.toolsIntro}
          </p>
          <ul>
            {tools.map((tool) => (
              <li key={tool.id} className="flex items-center justify-between gap-3 border-b border-border py-3">
                <span>
                  {tool.name}{" "}
                  <span className="font-mono text-sm text-muted-foreground">{tool.processNames.join(", ")}</span>
                </span>
                {tool.custom && (
                  <Button type="button" variant="outline" onClick={() => api.removeTool(tool.id).then(load)}>
                    {t.settings.remove}
                  </Button>
                )}
              </li>
            ))}
          </ul>
          <form className="grid gap-4" onSubmit={addTool}>
            <Field id="tool-name" label={t.settings.customTool}>
              <Input id="tool-name" className="h-10" value={toolName} onChange={(e) => setToolName(e.target.value)} />
            </Field>
            <Field id="process-name" label={t.settings.processName} hint={t.settings.processHint}>
              <Input
                id="process-name"
                className="h-10 font-mono"
                value={processName}
                onChange={(e) => setProcessName(e.target.value)}
              />
            </Field>
            <Button size="lg">{t.settings.addExecutable}</Button>
          </form>
          {templates.length > 0 && (
            <div className="grid gap-2">
              <h2 className="text-base font-medium">{t.settings.recurringRules}</h2>
              {templates.map((row) => (
                <div key={row.id} className="flex items-center justify-between gap-3 border-b border-border py-3">
                  <span>
                    {row.task} · {t.recurrence[row.recurrence as Recurrence] ?? row.recurrence}
                  </span>
                  <Button type="button" variant="outline" onClick={() => api.endRule(row.id).then(load)}>
                    {t.settings.endRule}
                  </Button>
                </div>
              ))}
            </div>
          )}
        </TabsContent>

        <TabsContent value="enforcer" className="mt-4 grid max-w-xl gap-4">
          <p className="text-sm text-muted-foreground">
            {t.settings.enforcerIntro}
          </p>
          <div className="flex flex-wrap gap-2">
            <Button
              size="lg"
              type="button"
              onClick={() =>
                api
                  .installEnforcer()
                  .then((path) => setNotice(t.settings.installed(path)))
                  .catch((err) => setError(formatError(err, t)))
              }
            >
              {t.settings.installPersistence}
            </Button>
            <Button
              size="lg"
              type="button"
              variant="outline"
              onClick={() =>
                api
                  .uninstallPersistence()
                  .then(() => setNotice(t.settings.loginRemoved))
                  .catch((err) => setError(formatError(err, t)))
              }
            >
              {t.settings.removeLoginItem}
            </Button>
          </div>
        </TabsContent>
      </Tabs>

      <AlertDialog open={pendingDelete !== null} onOpenChange={(open) => !open && setPendingDelete(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.settings.removeContactTitle(pendingDelete?.name ?? "")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t.settings.removeContactBody}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.settings.keepContact}</AlertDialogCancel>
            <AlertDialogAction onClick={confirmRemoveContact}>{t.settings.remove}</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <AlertDialog open={pendingHonor} onOpenChange={(open) => !open && setPendingHonor(false)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t.settings.honorDialogTitle}</AlertDialogTitle>
            <AlertDialogDescription>
              {t.settings.honorDialogBody}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.settings.keepHard}</AlertDialogCancel>
            <AlertDialogAction onClick={() => void saveLockMode("honor")}>
              {t.settings.honorTitle}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </section>
  );
}
