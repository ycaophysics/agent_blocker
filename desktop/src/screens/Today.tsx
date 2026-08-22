import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { AppSettings, Commitment, Contact, TodaySnapshot } from "../types";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Field } from "@/components/field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { formatError, formatWhen, localizeRuntime } from "@/lib/format";
import { isAccountable } from "@/lib/setup";
import { cn } from "@/lib/utils";
import { dateLocale, useI18n } from "@/i18n";
import type { Messages } from "@/i18n/en";
import type { CommitmentState } from "../types";

function stateLabel(state: string, t: Messages): string {
  return t.states[state as CommitmentState] ?? state.replace(/_/g, " ");
}

export function Today() {
  const { t, locale } = useI18n();
  const when = (iso: string | null | undefined) => formatWhen(iso, dateLocale(locale));
  const [snap, setSnap] = useState<TodaySnapshot | null>(null);
  const [loadError, setLoadError] = useState("");
  const [error, setError] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [evidence, setEvidence] = useState<Record<string, string>>({});
  const [reason, setReason] = useState<Record<string, string>>({});
  const [overrideFor, setOverrideFor] = useState<string | null>(null);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [tamperContact, setTamperContact] = useState("");
  const [tamperReason, setTamperReason] = useState("");
  const [tamperBusy, setTamperBusy] = useState(false);

  async function refresh() {
    try {
      const [today, nextSettings] = await Promise.all([api.today(), api.settings()]);
      setSnap(today);
      setSettings(nextSettings);
      setLoadError("");
    } catch (err) {
      setLoadError(formatError(err, t));
    }
    try {
      setContacts(await api.contacts());
    } catch {
      // Contacts are only needed for the tamper panel.
    }
  }

  useEffect(() => {
    refresh();
    const timer = window.setInterval(refresh, 2000);
    return () => window.clearInterval(timer);
  }, [locale]);

  async function onComplete(row: Commitment) {
    setBusyId(row.id);
    setError("");
    try {
      await api.complete(row.id, evidence[row.id] || null);
    } catch (err) {
      setError(formatError(err, t));
    } finally {
      setBusyId(null);
      await refresh();
    }
  }

  async function onClearTamper() {
    setTamperBusy(true);
    setError("");
    try {
      await api.clearTamper();
    } catch (err) {
      setError(formatError(err, t));
    } finally {
      setTamperBusy(false);
      await refresh();
    }
  }

  async function onOverride(e: FormEvent, row: Commitment) {
    e.preventDefault();
    setBusyId(row.id);
    setError("");
    try {
      await api.requestOverride(row.id, reason[row.id] || "");
      setOverrideFor(null);
    } catch (err) {
      setError(formatError(err, t));
    } finally {
      setBusyId(null);
      await refresh();
    }
  }

  async function onTamperOverride(e: FormEvent) {
    e.preventDefault();
    setTamperBusy(true);
    setError("");
    try {
      await api.requestTamperOverride(tamperContact, tamperReason);
      setTamperReason("");
    } catch (err) {
      setError(formatError(err, t));
    } finally {
      setTamperBusy(false);
      await refresh();
    }
  }

  if (!snap) {
    return loadError ? (
      <Alert variant="destructive">
        <AlertTitle>{t.today.loadFailedTitle}</AlertTitle>
        <AlertDescription>
          {loadError} {t.today.loadFailedBody}
        </AlertDescription>
      </Alert>
    ) : (
      <div className="grid gap-4">
        <Skeleton className="h-28 w-full" />
        <Skeleton className="h-40 w-full" />
      </div>
    );
  }

  const status = snap.locked ? t.status.agentsLocked : t.status.agentsUnlocked;
  const accountable = isAccountable(settings);

  return (
    <section className="grid gap-6">
      <div
        className={cn(
          "rounded-lg px-5 py-6 ring-1",
          snap.locked
            ? "bg-destructive/10 ring-destructive/40"
            : "bg-card ring-foreground/10",
        )}
      >
        <p
          className={cn(
            "font-mono text-xs text-muted-foreground",
            locale === "zh-CN" ? "tracking-widest" : "tracking-[0.16em] uppercase",
          )}
        >
          {t.today.codingAgents}
        </p>
        <h1
          className={cn(
            "mt-1 font-mono text-5xl font-medium",
            locale === "zh-CN" ? "tracking-normal" : "tracking-tight",
            snap.locked ? "text-destructive" : "text-unlocked",
          )}
        >
          {status}
        </h1>
      </div>

      {snap.enforcerError && (
        <Alert variant="destructive">
          <AlertTitle>{t.today.enforcerFailedTitle}</AlertTitle>
          <AlertDescription>{snap.enforcerError}</AlertDescription>
        </Alert>
      )}
      {!snap.enforcerRunning && !snap.enforcerError && (
        <Alert variant="destructive">
          <AlertTitle>{t.today.enforcerStoppedTitle}</AlertTitle>
          <AlertDescription>{t.today.enforcerStoppedBody}</AlertDescription>
        </Alert>
      )}
      {accountable && snap.unregisteredOverrides.length > 0 && (
        <Alert>
          <AlertTitle>{t.today.overridePendingTitle}</AlertTitle>
          <AlertDescription>
            {t.today.overridePendingBody(snap.unregisteredOverrides.length)}
          </AlertDescription>
        </Alert>
      )}
      {loadError && (
        <Alert variant="destructive">
          <AlertTitle>{t.today.refreshFailed}</AlertTitle>
          <AlertDescription>{loadError}</AlertDescription>
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertTitle>{t.today.actionFailed}</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}

      {snap.tamper && (
        <Card className="ring-destructive/40">
          <CardHeader>
            <p
              className={cn(
                "font-mono text-xs text-destructive",
                locale === "zh-CN" ? "tracking-widest" : "tracking-[0.16em] uppercase",
              )}
            >
              {t.today.tamperLabel}
            </p>
            <CardTitle>{t.today.tamperTitle}</CardTitle>
            <CardDescription>
              {t.today.tamperBody(
                localizeRuntime(snap.tamper.reason, t),
                when(snap.tamper.detectedAt),
                accountable ? t.today.untilContactApproves : t.today.untilYouClear,
              )}
            </CardDescription>
          </CardHeader>
          <CardContent>
            {accountable ? (
              snap.tamperOverrideRequested ? (
                <p className="text-sm text-muted-foreground">
                  {t.today.tamperWaiting(snap.tamper.id)}
                </p>
              ) : contacts.length === 0 ? (
                <p className="text-sm text-destructive">{t.today.tamperNeedContact}</p>
              ) : (
                <form className="grid gap-4" onSubmit={onTamperOverride}>
                  <Field label={t.today.whoReviews}>
                    <Select value={tamperContact} onValueChange={setTamperContact} required>
                      <SelectTrigger className="h-10 w-full">
                        <SelectValue placeholder={t.today.selectContact} />
                      </SelectTrigger>
                      <SelectContent>
                        {contacts.map((c) => (
                          <SelectItem key={c.id} value={c.id}>
                            {c.name} · {c.phone}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  </Field>
                  <Field label={t.today.whatHappened}>
                    <Textarea
                      required
                      value={tamperReason}
                      onChange={(e) => setTamperReason(e.target.value)}
                    />
                  </Field>
                  <Button variant="destructive" size="lg" disabled={tamperBusy}>
                    {t.today.askClearTamper}
                  </Button>
                </form>
              )
            ) : (
              <Button variant="destructive" size="lg" disabled={tamperBusy} onClick={onClearTamper}>
                {t.today.clearLock}
              </Button>
            )}
          </CardContent>
        </Card>
      )}

      {snap.commitments.length === 0
        ? !snap.tamper && (
            <div className="rounded-lg border border-dashed border-border px-5 py-8">
              <h2 className="text-lg font-medium">{t.today.noCommitment}</h2>
              <p className="mt-1 text-sm text-muted-foreground">
                {t.today.noCommitmentBody}
              </p>
            </div>
          )
        : snap.commitments.map((row) => (
            <Card key={row.id}>
              <CardHeader>
                <p
                  className={cn(
                    "font-mono text-xs text-muted-foreground",
                    locale === "zh-CN" ? "tracking-widest" : "tracking-[0.16em] uppercase",
                  )}
                >
                  {stateLabel(row.state, t)}
                </p>
                <CardTitle className="text-xl">{row.task}</CardTitle>
                {row.description ? <CardDescription>{row.description}</CardDescription> : null}
                {row.deadline ? (
                  <CardDescription>{t.today.deadline(when(row.deadline))}</CardDescription>
                ) : null}
                {row.state === "OVERRIDE_REQUESTED" && (
                  <CardDescription>
                    {t.today.waitingApproval(row.overrideCode ?? "")}
                  </CardDescription>
                )}
                {row.state === "OVERRIDE_DENIED" && (
                  <p className="text-sm text-destructive">
                    {t.today.overrideDenied}
                  </p>
                )}
              </CardHeader>
              <CardContent className="grid gap-4">
                <Field id={`evidence-${row.id}`} label={t.today.optionalEvidence}>
                  <Input
                    id={`evidence-${row.id}`}
                    className="h-10"
                    value={evidence[row.id] || row.evidenceValue || ""}
                    onChange={(e) =>
                      setEvidence((current) => ({ ...current, [row.id]: e.target.value }))
                    }
                    placeholder={t.today.evidencePlaceholder}
                  />
                </Field>
                <p className="text-sm text-muted-foreground">{t.today.finishedThenUnlocks}</p>
                <div className="flex flex-wrap gap-2">
                  <Button
                    size="lg"
                    disabled={busyId === row.id}
                    onClick={() => onComplete(row)}
                  >
                    {t.today.iFinished}
                  </Button>
                  <Button
                    size="lg"
                    variant="destructive"
                    disabled={busyId === row.id}
                    onClick={() => setOverrideFor(row.id)}
                  >
                    {accountable ? t.today.requestOverride : t.today.unlockMyself}
                  </Button>
                </div>
                {overrideFor === row.id && (
                  <form className="grid gap-3 border-t border-border pt-4" onSubmit={(e) => onOverride(e, row)}>
                    <p className="text-sm">
                      {accountable ? t.today.overrideAccountable : t.today.overrideHonor}
                    </p>
                    <Field label={t.today.reason}>
                      <Textarea
                        required
                        value={reason[row.id] || ""}
                        onChange={(e) =>
                          setReason((current) => ({ ...current, [row.id]: e.target.value }))
                        }
                      />
                    </Field>
                    <Button variant="destructive" size="lg" disabled={busyId === row.id}>
                      {accountable ? t.today.sendOverride : t.today.textAndUnlock}
                    </Button>
                  </form>
                )}
              </CardContent>
            </Card>
          ))}
    </section>
  );
}
