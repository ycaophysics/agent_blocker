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
import { formatError, formatWhen } from "@/lib/format";
import { isAccountable } from "@/lib/setup";
import { cn } from "@/lib/utils";

function stateLabel(state: string): string {
  return state.replace(/_/g, " ");
}

export function Today() {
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
      setLoadError(formatError(err));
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
  }, []);

  async function onComplete(row: Commitment) {
    setBusyId(row.id);
    setError("");
    try {
      await api.complete(row.id, evidence[row.id] || null);
    } catch (err) {
      setError(formatError(err));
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
      setError(formatError(err));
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
      setError(formatError(err));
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
      setError(formatError(err));
    } finally {
      setTamperBusy(false);
      await refresh();
    }
  }

  if (!snap) {
    return loadError ? (
      <Alert variant="destructive">
        <AlertTitle>Could not read lock state</AlertTitle>
        <AlertDescription>
          {loadError} Coding agents stay locked while this is broken. The background process does
          not depend on this window.
        </AlertDescription>
      </Alert>
    ) : (
      <div className="grid gap-4">
        <Skeleton className="h-28 w-full" />
        <Skeleton className="h-40 w-full" />
      </div>
    );
  }

  const status = snap.locked ? "LOCKED" : "UNLOCKED";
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
        <p className="font-mono text-xs tracking-[0.16em] text-muted-foreground uppercase">
          Coding agents
        </p>
        <h1
          className={cn(
            "mt-1 font-mono text-5xl font-medium tracking-tight",
            snap.locked ? "text-destructive" : "text-unlocked",
          )}
        >
          {status}
        </h1>
      </div>

      {snap.enforcerError && (
        <Alert variant="destructive">
          <AlertTitle>Background lock failed to start</AlertTitle>
          <AlertDescription>{snap.enforcerError}</AlertDescription>
        </Alert>
      )}
      {!snap.enforcerRunning && !snap.enforcerError && (
        <Alert variant="destructive">
          <AlertTitle>Background lock is not running</AlertTitle>
          <AlertDescription>Open Setup and install it, or the GUI is only a display.</AlertDescription>
        </Alert>
      )}
      {accountable && snap.unregisteredOverrides.length > 0 && (
        <Alert>
          <AlertTitle>Override not on the approval server yet</AlertTitle>
          <AlertDescription>
            {snap.unregisteredOverrides.length} request(s) still retrying. Nothing unlocks until one
            is approved.
          </AlertDescription>
        </Alert>
      )}
      {loadError && (
        <Alert variant="destructive">
          <AlertTitle>Refresh failed</AlertTitle>
          <AlertDescription>{loadError}</AlertDescription>
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertTitle>Action failed</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}

      {snap.tamper && (
        <Card className="ring-destructive/40">
          <CardHeader>
            <p className="font-mono text-xs tracking-[0.16em] text-destructive uppercase">
              Tamper detected
            </p>
            <CardTitle>Records were changed outside the app</CardTitle>
            <CardDescription>
              {snap.tamper.reason} Detected {formatWhen(snap.tamper.detectedAt)}. Coding agents stay
              locked until {accountable ? "a contact approves" : "you clear it here"}.
            </CardDescription>
          </CardHeader>
          <CardContent>
            {accountable ? (
              snap.tamperOverrideRequested ? (
                <p className="text-sm text-muted-foreground">
                  Request sent. Waiting for a reply. Reference {snap.tamper.id}.
                </p>
              ) : contacts.length === 0 ? (
                <p className="text-sm text-destructive">Add a contact in Setup to ask for a review.</p>
              ) : (
                <form className="grid gap-4" onSubmit={onTamperOverride}>
                  <Field label="Who should review this">
                    <Select value={tamperContact} onValueChange={setTamperContact} required>
                      <SelectTrigger className="h-10 w-full">
                        <SelectValue placeholder="Select a contact" />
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
                  <Field label="What happened">
                    <Textarea
                      required
                      value={tamperReason}
                      onChange={(e) => setTamperReason(e.target.value)}
                    />
                  </Field>
                  <Button variant="destructive" size="lg" disabled={tamperBusy}>
                    Ask them to clear the tamper lock
                  </Button>
                </form>
              )
            ) : (
              <Button variant="destructive" size="lg" disabled={tamperBusy} onClick={onClearTamper}>
                Clear this lock
              </Button>
            )}
          </CardContent>
        </Card>
      )}

      {snap.commitments.length === 0
        ? !snap.tamper && (
            <div className="rounded-lg border border-dashed border-border px-5 py-8">
              <h2 className="text-lg font-medium">No active commitment</h2>
              <p className="mt-1 text-sm text-muted-foreground">
                You write the task. Until then, coding tools are unlocked.
              </p>
            </div>
          )
        : snap.commitments.map((row) => (
            <Card key={row.id}>
              <CardHeader>
                <p className="font-mono text-xs tracking-[0.16em] text-muted-foreground uppercase">
                  {stateLabel(row.state)}
                </p>
                <CardTitle className="text-xl">{row.task}</CardTitle>
                {row.description ? <CardDescription>{row.description}</CardDescription> : null}
                {row.deadline ? (
                  <CardDescription>Deadline {formatWhen(row.deadline)}</CardDescription>
                ) : null}
                {row.state === "OVERRIDE_REQUESTED" && (
                  <CardDescription>
                    Waiting for approval. Reply code {row.overrideCode}.
                  </CardDescription>
                )}
                {row.state === "OVERRIDE_DENIED" && (
                  <p className="text-sm text-destructive">
                    Override denied. Do the task, or ask again with a new reason.
                  </p>
                )}
              </CardHeader>
              <CardContent className="grid gap-4">
                <Field id={`evidence-${row.id}`} label="Optional evidence">
                  <Input
                    id={`evidence-${row.id}`}
                    className="h-10"
                    value={evidence[row.id] || row.evidenceValue || ""}
                    onChange={(e) =>
                      setEvidence((current) => ({ ...current, [row.id]: e.target.value }))
                    }
                    placeholder="Note, URL, count, or file path"
                  />
                </Field>
                <p className="text-sm text-muted-foreground">I finished texts them, then unlocks.</p>
                <div className="flex flex-wrap gap-2">
                  <Button
                    size="lg"
                    disabled={busyId === row.id}
                    onClick={() => onComplete(row)}
                  >
                    I finished
                  </Button>
                  <Button
                    size="lg"
                    variant="destructive"
                    disabled={busyId === row.id}
                    onClick={() => setOverrideFor(row.id)}
                  >
                    {accountable ? "Request override" : "I didn’t — unlock myself"}
                  </Button>
                </div>
                {overrideFor === row.id && (
                  <form className="grid gap-3 border-t border-border pt-4" onSubmit={(e) => onOverride(e, row)}>
                    <p className="text-sm">
                      {accountable
                        ? "You are declaring you did not do the task. Your contact is texted. Coding stays locked until they approve."
                        : "You are declaring you did not do the task. Your contact is texted. Then tools unlock. They do not have to reply."}
                    </p>
                    <Field label="Reason">
                      <Textarea
                        required
                        value={reason[row.id] || ""}
                        onChange={(e) =>
                          setReason((current) => ({ ...current, [row.id]: e.target.value }))
                        }
                      />
                    </Field>
                    <Button variant="destructive" size="lg" disabled={busyId === row.id}>
                      {accountable ? "Send override request" : "Text them and unlock"}
                    </Button>
                  </form>
                )}
              </CardContent>
            </Card>
          ))}
    </section>
  );
}
