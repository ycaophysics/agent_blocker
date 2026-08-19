import { FormEvent, useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type { AppSettings, Contact, LockMode } from "../types";
import { CopyLine } from "@/components/copy-line";
import { Field } from "@/components/field";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import {
  formatError,
  openExternal,
  randomSecret,
  webhookUrl,
} from "@/lib/format";
import { evaluateSetup, isAccountable, setupComplete, setupProgress } from "@/lib/setup";
import { cn } from "@/lib/utils";

function looksLikeLocalhost(url: string): boolean {
  return /127\.0\.0\.1|localhost/i.test(url);
}

export function SetupScreen({
  onFinished,
  onChanged,
}: {
  onFinished: () => void;
  onChanged: () => void;
}) {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [enforcerRunning, setEnforcerRunning] = useState(false);
  const [loadError, setLoadError] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState(0);
  const [displayName, setDisplayName] = useState("");
  const [backendUrl, setBackendUrl] = useState("");
  const [signing, setSigning] = useState("");
  const [clientToken, setClientToken] = useState("");
  const [webhookSecret, setWebhookSecret] = useState("");
  const [fromNumber, setFromNumber] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [apiSecret, setApiSecret] = useState("");
  const [contactName, setContactName] = useState("");
  const [contactPhone, setContactPhone] = useState("");

  const steps = useMemo(
    () => evaluateSetup(settings, contacts.length, enforcerRunning),
    [settings, contacts.length, enforcerRunning],
  );
  const progress = setupProgress(steps);
  const current = steps[step] ?? steps[0];

  async function load() {
    setLoadError("");
    const [nextSettings, nextContacts, today] = await Promise.all([
      api.settings(),
      api.contacts(),
      api.today(),
    ]);
    setSettings(nextSettings);
    setContacts(nextContacts);
    setEnforcerRunning(today.enforcerRunning);
    setDisplayName(nextSettings.displayName);
    setBackendUrl(looksLikeLocalhost(nextSettings.backendUrl) ? "" : nextSettings.backendUrl);
    setFromNumber(nextSettings.sendblueFromNumber);
    return {
      settings: nextSettings,
      steps: evaluateSetup(nextSettings, nextContacts.length, today.enforcerRunning),
    };
  }

  function jumpToFirstOpen(nextSteps: ReturnType<typeof evaluateSetup>) {
    const firstOpen = nextSteps.findIndex((item) => !item.done);
    setStep(firstOpen === -1 ? nextSteps.length - 1 : firstOpen);
  }

  useEffect(() => {
    load()
      .then(({ steps: nextSteps }) => {
        jumpToFirstOpen(nextSteps);
      })
      .catch((err) => setLoadError(formatError(err)));
  }, []);

  function goNext() {
    setError("");
    setNotice("");
    setStep((index) => Math.min(index + 1, steps.length - 1));
  }

  async function persistSettings(patch: {
    displayName?: string;
    backendUrl?: string;
    sendblueFromNumber?: string;
    sendblueApiKeyId?: string;
    sendblueApiSecret?: string;
    overrideSigningSecret?: string;
    backendClientToken?: string;
    lockMode?: LockMode;
  }) {
    if (!settings) return;
    const next = await api.saveSettings({
      displayName: patch.displayName ?? displayName,
      backendUrl: patch.backendUrl ?? backendUrl,
      sendblueFromNumber: patch.sendblueFromNumber ?? fromNumber,
      sendblueApiKeyId: patch.sendblueApiKeyId,
      sendblueApiSecret: patch.sendblueApiSecret,
      overrideSigningSecret: patch.overrideSigningSecret,
      backendClientToken: patch.backendClientToken,
      lockMode: patch.lockMode,
    });
    setSettings(next);
    onChanged();
    return next;
  }

  async function chooseMode(mode: LockMode) {
    setBusy(true);
    setError("");
    try {
      await persistSettings({ lockMode: mode });
      const { steps: nextSteps } = await load();
      jumpToFirstOpen(nextSteps);
    } catch (err) {
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  async function saveName(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await persistSettings({ displayName });
      goNext();
    } catch (err) {
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  async function saveContact(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await api.saveContact({
        name: contactName,
        phone: contactPhone,
        isGroup: false,
        memberPhones: [],
      });
      setContactName("");
      setContactPhone("");
      await load();
      onChanged();
      goNext();
    } catch (err) {
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  async function saveSendblue(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await persistSettings({
        sendblueFromNumber: fromNumber,
        sendblueApiKeyId: apiKey || undefined,
        sendblueApiSecret: apiSecret || undefined,
      });
      goNext();
    } catch (err) {
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  function makePasswords() {
    const approval = randomSecret();
    const app = randomSecret();
    const texts = randomSecret();
    setSigning(approval);
    setClientToken(app);
    setWebhookSecret(texts);
    setNotice("Passwords created. Copy them into Railway, then paste the website address below.");
  }

  async function saveBackend(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await persistSettings({
        backendUrl,
        overrideSigningSecret: signing || undefined,
        backendClientToken: clientToken || undefined,
      });
      setNotice(await api.testBackendConnection());
      goNext();
    } catch (err) {
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  async function installLock() {
    setBusy(true);
    setError("");
    try {
      await api.installEnforcer();
      setNotice("This window can close. Coding tools stay blocked.");
      await load();
      onChanged();
    } catch (err) {
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  if (!settings) {
    return loadError ? (
      <Alert variant="destructive">
        <AlertTitle>Could not open setup</AlertTitle>
        <AlertDescription>{loadError}</AlertDescription>
      </Alert>
    ) : (
      <p className="text-muted-foreground">Loading…</p>
    );
  }

  if (current.id === "mode") {
    return (
      <section className="grid max-w-xl gap-6">
        <div>
          <p className="text-sm text-muted-foreground">How this app works</p>
          <h1 className="mt-1 text-3xl font-medium tracking-tight">You write a task. Coding tools lock.</h1>
          <p className="mt-3 text-muted-foreground">
            When you finish, this app texts the person you name. Every time. Tools unlock after that
            text goes out.
          </p>
          <p className="text-muted-foreground">If you give up instead, that’s the part you choose.</p>
        </div>
        {error && (
          <Alert variant="destructive">
            <AlertTitle>That didn’t work</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        <div className="grid gap-3">
          <button
            type="button"
            disabled={busy}
            onClick={() => chooseMode("honor")}
            className={cn(
              "rounded-lg border border-border px-5 py-5 text-left transition-colors hover:bg-muted/40",
              "focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
            )}
          >
            <p className="text-lg font-medium">I can give up without a reply</p>
            <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
              They get a text when you finish, and if you give up. If you give up, you unlock after
              that text goes out. They do not have to reply. No website.
            </p>
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => chooseMode("accountable")}
            className={cn(
              "rounded-lg border border-border px-5 py-5 text-left transition-colors hover:bg-muted/40",
              "focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
            )}
          >
            <p className="text-lg font-medium">They have to reply yes if I give up</p>
            <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
              They still get a text when you finish. If you don’t finish, they have to text yes.
              There is no unlock button on this computer. Needs a tiny website you don’t control.
            </p>
          </button>
        </div>
      </section>
    );
  }

  const honor = !isAccountable(settings);
  const showStepNav = steps.length > 1;

  return (
    <section className="flex flex-col gap-6">
      <div className="grid gap-2">
        {showStepNav && (
          <p className="text-sm text-muted-foreground">
            Step {step + 1} of {steps.length} · {progress.done} done
          </p>
        )}
        <h1 className="text-3xl font-medium tracking-tight">Get ready to lock</h1>
        <Button
          type="button"
          variant="link"
          className="h-auto w-fit px-0"
          disabled={busy}
          onClick={() => chooseMode(honor ? "accountable" : "honor")}
        >
          {honor
            ? "They should have to reply yes if I give up"
            : "I can give up without a reply instead"}
        </Button>
        {showStepNav && (
          <Progress value={(progress.done / Math.max(progress.total, 1)) * 100} className="mt-2 h-1.5" />
        )}
      </div>

      {showStepNav && (
        <ol className={`grid gap-2 ${steps.length >= 5 ? "sm:grid-cols-5" : "sm:grid-cols-4"}`}>
          {steps.map((item, index) => (
            <li key={item.id}>
              <button
                type="button"
                onClick={() => {
                  setError("");
                  setNotice("");
                  setStep(index);
                }}
                className={`flex min-h-16 w-full flex-col gap-1 rounded-md border px-3 py-2 text-left text-sm ${
                  index === step
                    ? "border-primary bg-primary text-primary-foreground"
                    : item.done
                      ? "border-border text-foreground"
                      : "border-dashed border-border text-muted-foreground"
                }`}
              >
                <span className="text-[11px] uppercase tracking-wide">
                  {index + 1} · {item.done ? "done" : "next"}
                </span>
                {item.title}
              </button>
            </li>
          ))}
        </ol>
      )}

      {error && (
        <Alert variant="destructive">
          <AlertTitle>That didn’t work</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      {notice && (
        <Alert>
          <AlertTitle>Saved</AlertTitle>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      )}

      <Card>
        {current.id === "name" && (
          <>
            <CardHeader>
              <CardTitle>What should texts call you?</CardTitle>
              <CardDescription>
                Your person will see this name: “Alex marked the task complete.”
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="grid gap-4" onSubmit={saveName}>
                <Field id="setup-name" label="Your name">
                  <Input
                    id="setup-name"
                    className="h-10"
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                    required
                    autoComplete="name"
                  />
                </Field>
                <Button size="lg" className="h-11 w-fit" disabled={busy || !displayName.trim()}>
                  Continue
                </Button>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "contact" && (
          <>
            <CardHeader>
              <CardTitle>Who gets a text when you finish?</CardTitle>
              <CardDescription>
                {honor
                  ? "Every time you finish or give up, they get a message. They do not have to reply for you to unlock."
                  : "Every time you mark a task done, they get a message. If you give up, they have to text yes."}
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="grid gap-4" onSubmit={saveContact}>
                {contacts.length > 0 && (
                  <ul className="grid gap-2">
                    {contacts.map((contact) => (
                      <li
                        key={contact.id}
                        className="flex justify-between gap-3 border-b border-border py-2 text-sm"
                      >
                        <span>{contact.name}</span>
                        <span className="text-muted-foreground">{contact.phone}</span>
                      </li>
                    ))}
                  </ul>
                )}
                <Field id="setup-contact-name" label="Their name">
                  <Input
                    id="setup-contact-name"
                    className="h-10"
                    value={contactName}
                    onChange={(e) => setContactName(e.target.value)}
                    required
                  />
                </Field>
                <Field
                  id="setup-contact-phone"
                  label="Their phone"
                  hint="Include country code, like +1 555 123 4567"
                >
                  <Input
                    id="setup-contact-phone"
                    className="h-10"
                    value={contactPhone}
                    onChange={(e) => setContactPhone(e.target.value)}
                    placeholder="+1 555 123 4567"
                    required
                  />
                </Field>
                <div className="flex flex-wrap gap-2">
                  <Button size="lg" className="h-11" disabled={busy}>
                    Save this person
                  </Button>
                  {contacts.length > 0 && (
                    <Button type="button" size="lg" className="h-11" variant="outline" onClick={goNext}>
                      Continue
                    </Button>
                  )}
                </div>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "sendblue" && (
          <>
            <CardHeader>
              <CardTitle>How do the texts get sent?</CardTitle>
              <CardDescription>
                This app does not text from your phone. It uses Sendblue, a paid iMessage/SMS
                service. Sign up, then paste the three values Sendblue shows you.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="grid gap-4" onSubmit={saveSendblue}>
                <Button
                  type="button"
                  variant="outline"
                  className="h-11 w-fit"
                  onClick={() => openExternal("https://sendblue.co")}
                >
                  Open Sendblue
                </Button>
                <Field
                  id="setup-from"
                  label="Number the texts come from"
                  hint="The Sendblue number, like +1 555 123 4567"
                >
                  <Input
                    id="setup-from"
                    className="h-10"
                    value={fromNumber}
                    onChange={(e) => setFromNumber(e.target.value)}
                    placeholder="+1 555 123 4567"
                    required
                  />
                </Field>
                <Field
                  id="setup-key"
                  label="Sendblue key"
                  hint={settings.sendblueConfigured ? "Already saved. Leave blank to keep it." : "Called API key id in Sendblue"}
                >
                  <Input
                    id="setup-key"
                    className="h-10"
                    type="password"
                    value={apiKey}
                    onChange={(e) => setApiKey(e.target.value)}
                    autoComplete="off"
                  />
                </Field>
                <Field id="setup-secret" label="Sendblue password" hint="Called API secret in Sendblue">
                  <Input
                    id="setup-secret"
                    className="h-10"
                    type="password"
                    value={apiSecret}
                    onChange={(e) => setApiSecret(e.target.value)}
                    autoComplete="off"
                  />
                </Field>
                <Button size="lg" className="h-11 w-fit" disabled={busy}>
                  Save texting
                </Button>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "backend" && (
          <>
            <CardHeader>
              <CardTitle>Why a website?</CardTitle>
              <CardDescription>
                If “yes, unlock me” lived on this computer, you could click it. So a tiny website
                on the internet is the only place that records your person’s reply. You set it up
                once. You never log into it to cheat.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="grid gap-5" onSubmit={saveBackend}>
                <ol className="grid list-decimal gap-2 pl-5 text-sm leading-relaxed text-muted-foreground">
                  <li>Create passwords here (so you don’t have to invent them).</li>
                  <li>Open Railway and deploy this GitHub project. Root folder: backend.</li>
                  <li>Paste the passwords into Railway → Variables, using the names shown.</li>
                  <li>Generate a public address, then paste that address below.</li>
                </ol>
                <div className="flex flex-wrap gap-2">
                  <Button type="button" className="h-11" onClick={makePasswords}>
                    Create passwords
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    className="h-11"
                    onClick={() => openExternal("https://railway.app")}
                  >
                    Open Railway
                  </Button>
                </div>
                <div className="grid gap-2">
                  <p className="text-sm font-medium">Paste these into Railway Variables</p>
                  <CopyLine
                    name="OVERRIDE_SIGNING_SECRET"
                    hint="Proves a yes is real"
                    value={signing}
                  />
                  <CopyLine
                    name="CLIENT_API_TOKEN"
                    hint="Lets this app ask the website"
                    value={clientToken}
                  />
                  <CopyLine
                    name="SENDBLUE_WEBHOOK_SECRET"
                    hint="Proves a text is really from Sendblue — also paste this in Sendblue as the webhook secret"
                    value={webhookSecret}
                  />
                  <CopyLine
                    name="SENDBLUE_FROM_NUMBER"
                    hint="Same number as the previous step"
                    value={fromNumber}
                  />
                  {apiKey ? (
                    <CopyLine name="SENDBLUE_API_KEY_ID" hint="Same Sendblue key as the previous step" value={apiKey} />
                  ) : (
                    <p className="text-sm text-muted-foreground">
                      Also add SENDBLUE_API_KEY_ID and SENDBLUE_API_SECRET on Railway, copied from Sendblue.
                    </p>
                  )}
                  {apiSecret ? (
                    <CopyLine name="SENDBLUE_API_SECRET" hint="Same Sendblue password as the previous step" value={apiSecret} />
                  ) : null}
                </div>
                {backendUrl && !looksLikeLocalhost(backendUrl) && webhookSecret && (
                  <CopyLine
                    name="Sendblue incoming-text address"
                    hint="On Sendblue, set the receive webhook to this"
                    value={webhookUrl(backendUrl)}
                  />
                )}
                <Field
                  id="setup-url"
                  label="The public address Railway gives you"
                  hint="Starts with https://. Not this computer — if it ran here, you could unlock yourself."
                >
                  <Input
                    id="setup-url"
                    className="h-10"
                    value={backendUrl}
                    onChange={(e) => setBackendUrl(e.target.value)}
                    placeholder="https://"
                    required
                  />
                </Field>
                <Field
                  id="setup-signing"
                  label="Approval password"
                  hint={
                    settings.overrideSigningSecretConfigured
                      ? "Already saved. Leave blank to keep it."
                      : "Same as OVERRIDE_SIGNING_SECRET above"
                  }
                >
                  <Input
                    id="setup-signing"
                    className="h-10"
                    type="password"
                    value={signing}
                    onChange={(e) => setSigning(e.target.value)}
                    autoComplete="off"
                  />
                </Field>
                <Field
                  id="setup-token"
                  label="App password"
                  hint={
                    settings.backendClientTokenConfigured
                      ? "Already saved. Leave blank to keep it."
                      : "Same as CLIENT_API_TOKEN above"
                  }
                >
                  <Input
                    id="setup-token"
                    className="h-10"
                    type="password"
                    value={clientToken}
                    onChange={(e) => setClientToken(e.target.value)}
                    autoComplete="off"
                  />
                </Field>
                <Button size="lg" className="h-11 w-fit" disabled={busy}>
                  {busy ? "Checking…" : "Check that it works"}
                </Button>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "enforcer" && (
          <>
            <CardHeader>
              <CardTitle>Keep blocking if you quit</CardTitle>
              <CardDescription>
                This window is just the controls. A small helper keeps coding tools blocked even
                after you close it.
              </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-4">
              <p className="text-sm text-muted-foreground">
                {enforcerRunning
                  ? "The helper is running. You can close this window."
                  : "The helper is off. Coding tools can still sneak through."}
              </p>
              <div className="flex flex-wrap gap-2">
                <Button size="lg" className="h-11" type="button" disabled={busy} onClick={installLock}>
                  Keep blocking after I quit
                </Button>
                {setupComplete(steps) && (
                  <Button size="lg" className="h-11" type="button" onClick={onFinished}>
                    I’m ready
                  </Button>
                )}
              </div>
              <Button
                type="button"
                variant="link"
                className="h-auto w-fit px-0"
                disabled={busy}
                onClick={() => chooseMode(honor ? "accountable" : "honor")}
              >
                {honor
                  ? "They should have to reply yes if I give up"
                  : "I can give up without a reply instead"}
              </Button>
            </CardContent>
          </>
        )}
      </Card>
    </section>
  );
}
