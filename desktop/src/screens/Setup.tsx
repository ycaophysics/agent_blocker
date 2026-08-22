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
  localizeRuntime,
  openExternal,
  randomSecret,
  webhookUrl,
} from "@/lib/format";
import { evaluateSetup, isAccountable, setupComplete, setupProgress, type SetupStepId } from "@/lib/setup";
import { cn } from "@/lib/utils";
import { useI18n } from "@/i18n";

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
  const { t, locale } = useI18n();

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
      .catch((err) => setLoadError(formatError(err, t)));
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
      setError(formatError(err, t));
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
      setError(formatError(err, t));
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
      setError(formatError(err, t));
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
      setError(formatError(err, t));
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
    setNotice(t.setup.passwordsCreated);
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
      setNotice(localizeRuntime(await api.testBackendConnection(), t));
      goNext();
    } catch (err) {
      setError(formatError(err, t));
    } finally {
      setBusy(false);
    }
  }

  async function installLock() {
    setBusy(true);
    setError("");
    try {
      await api.installEnforcer();
      setNotice(t.setup.windowCanClose);
      await load();
      onChanged();
    } catch (err) {
      setError(formatError(err, t));
    } finally {
      setBusy(false);
    }
  }

  if (!settings) {
    return loadError ? (
      <Alert variant="destructive">
        <AlertTitle>{t.setup.loadFailed}</AlertTitle>
        <AlertDescription>{loadError}</AlertDescription>
      </Alert>
    ) : (
      <p className="text-muted-foreground">{t.common.loading}</p>
    );
  }

  if (current.id === "mode") {
    return (
      <section className="grid max-w-xl gap-6">
        <div>
          <p className="text-sm text-muted-foreground">{t.setup.howItWorks}</p>
          <h1 className="mt-1 text-3xl font-medium tracking-tight">{t.setup.headline}</h1>
          <p className="mt-3 text-muted-foreground">
            {t.setup.finishTexts}
          </p>
          <p className="text-muted-foreground">{t.setup.giveUpChoice}</p>
        </div>
        {error && (
          <Alert variant="destructive">
            <AlertTitle>{t.setup.failed}</AlertTitle>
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
            <p className="text-lg font-medium">{t.setup.honorTitle}</p>
            <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
              {t.setup.honorBody}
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
            <p className="text-lg font-medium">{t.setup.accountableTitle}</p>
            <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
              {t.setup.accountableBody}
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
            {t.setup.stepOf(step + 1, steps.length, progress.done)}
          </p>
        )}
        <h1 className="text-3xl font-medium tracking-tight">{t.setup.getReady}</h1>
        <Button
          type="button"
          variant="link"
          className="h-auto w-fit px-0"
          disabled={busy}
          onClick={() => chooseMode(honor ? "accountable" : "honor")}
        >
          {honor ? t.setup.switchToAccountable : t.setup.switchToHonor}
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
                <span className={`text-[11px] tracking-wide ${locale === "zh-CN" ? "" : "uppercase"}`}>
                  {index + 1} · {item.done ? t.setup.done : t.setup.next}
                </span>
                {t.setup.steps[item.id as SetupStepId].title}
              </button>
            </li>
          ))}
        </ol>
      )}

      {error && (
        <Alert variant="destructive">
          <AlertTitle>{t.setup.failed}</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      {notice && (
        <Alert>
          <AlertTitle>{t.common.saved}</AlertTitle>
          <AlertDescription>{notice}</AlertDescription>
        </Alert>
      )}

      <Card>
        {current.id === "name" && (
          <>
            <CardHeader>
              <CardTitle>{t.setup.nameTitle}</CardTitle>
              <CardDescription>
                {t.setup.nameBody}
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="grid gap-4" onSubmit={saveName}>
                <Field id="setup-name" label={t.setup.yourName}>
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
                  {t.common.continue}
                </Button>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "contact" && (
          <>
            <CardHeader>
              <CardTitle>{t.setup.contactTitle}</CardTitle>
              <CardDescription>
                {honor ? t.setup.contactHonor : t.setup.contactAccountable}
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
                <Field id="setup-contact-name" label={t.setup.theirName}>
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
                  label={t.setup.theirPhone}
                  hint={t.setup.phoneHint}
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
                    {t.setup.savePerson}
                  </Button>
                  {contacts.length > 0 && (
                    <Button type="button" size="lg" className="h-11" variant="outline" onClick={goNext}>
                      {t.common.continue}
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
              <CardTitle>{t.setup.sendblueTitle}</CardTitle>
              <CardDescription>
                {t.setup.sendblueBody}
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
                  {t.setup.openSendblue}
                </Button>
                <Field
                  id="setup-from"
                  label={t.setup.fromNumber}
                  hint={t.setup.fromNumberHint}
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
                  label={t.setup.sendblueKey}
                  hint={settings.sendblueConfigured ? t.common.alreadySaved : t.setup.sendblueKeyHint}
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
                <Field id="setup-secret" label={t.setup.sendbluePassword} hint={t.setup.sendbluePasswordHint}>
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
                  {t.setup.saveTexting}
                </Button>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "backend" && (
          <>
            <CardHeader>
              <CardTitle>{t.setup.backendTitle}</CardTitle>
              <CardDescription>
                {t.setup.backendBody}
              </CardDescription>
            </CardHeader>
            <CardContent>
              <form className="grid gap-5" onSubmit={saveBackend}>
                <ol className="grid list-decimal gap-2 pl-5 text-sm leading-relaxed text-muted-foreground">
                  <li>{t.setup.backendStep1}</li>
                  <li>{t.setup.backendStep2}</li>
                  <li>{t.setup.backendStep3}</li>
                  <li>{t.setup.backendStep4}</li>
                </ol>
                <div className="flex flex-wrap gap-2">
                  <Button type="button" className="h-11" onClick={makePasswords}>
                    {t.setup.createPasswords}
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    className="h-11"
                    onClick={() => openExternal("https://railway.app")}
                  >
                    {t.setup.openRailway}
                  </Button>
                </div>
                <div className="grid gap-2">
                  <p className="text-sm font-medium">{t.setup.pasteVariables}</p>
                  <CopyLine
                    name="OVERRIDE_SIGNING_SECRET"
                    hint={t.setup.hintSigning}
                    value={signing}
                  />
                  <CopyLine
                    name="CLIENT_API_TOKEN"
                    hint={t.setup.hintClient}
                    value={clientToken}
                  />
                  <CopyLine
                    name="SENDBLUE_WEBHOOK_SECRET"
                    hint={t.setup.hintWebhook}
                    value={webhookSecret}
                  />
                  <CopyLine
                    name="SENDBLUE_FROM_NUMBER"
                    hint={t.setup.hintFromNumber}
                    value={fromNumber}
                  />
                  {apiKey ? (
                    <CopyLine name="SENDBLUE_API_KEY_ID" hint={t.setup.hintApiKey} value={apiKey} />
                  ) : (
                    <p className="text-sm text-muted-foreground">
                      {t.setup.missingSendblueVars}
                    </p>
                  )}
                  {apiSecret ? (
                    <CopyLine name="SENDBLUE_API_SECRET" hint={t.setup.hintApiSecret} value={apiSecret} />
                  ) : null}
                </div>
                {backendUrl && !looksLikeLocalhost(backendUrl) && webhookSecret && (
                  <CopyLine
                    name={t.setup.incomingAddress}
                    hint={t.setup.incomingHint}
                    value={webhookUrl(backendUrl)}
                  />
                )}
                <Field
                  id="setup-url"
                  label={t.setup.publicAddress}
                  hint={t.setup.publicAddressHint}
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
                  label={t.setup.approvalPassword}
                  hint={
                    settings.overrideSigningSecretConfigured
                      ? t.common.alreadySaved
                      : t.setup.approvalSame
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
                  label={t.setup.appPassword}
                  hint={
                    settings.backendClientTokenConfigured
                      ? t.common.alreadySaved
                      : t.setup.appSame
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
                  {busy ? t.common.checking : t.setup.checkWorks}
                </Button>
              </form>
            </CardContent>
          </>
        )}

        {current.id === "enforcer" && (
          <>
            <CardHeader>
              <CardTitle>{t.setup.enforcerTitle}</CardTitle>
              <CardDescription>
                {t.setup.enforcerBody}
              </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-4">
              <p className="text-sm text-muted-foreground">
                {enforcerRunning ? t.setup.helperOn : t.setup.helperOff}
              </p>
              <div className="flex flex-wrap gap-2">
                <Button size="lg" className="h-11" type="button" disabled={busy} onClick={installLock}>
                  {t.setup.keepBlocking}
                </Button>
                {setupComplete(steps) && (
                  <Button size="lg" className="h-11" type="button" onClick={onFinished}>
                    {t.setup.imReady}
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
                {honor ? t.setup.switchToAccountable : t.setup.switchToHonor}
              </Button>
            </CardContent>
          </>
        )}
      </Card>
    </section>
  );
}
