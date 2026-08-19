import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { Commitment, Contact, TodaySnapshot } from "../types";

export function Today() {
  const [snap, setSnap] = useState<TodaySnapshot | null>(null);
  const [loadError, setLoadError] = useState("");
  const [error, setError] = useState("");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [evidence, setEvidence] = useState<Record<string, string>>({});
  const [reason, setReason] = useState<Record<string, string>>({});
  const [overrideFor, setOverrideFor] = useState<string | null>(null);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [tamperContact, setTamperContact] = useState("");
  const [tamperReason, setTamperReason] = useState("");
  const [tamperBusy, setTamperBusy] = useState(false);

  async function refresh() {
    try {
      setSnap(await api.today());
      setLoadError("");
    } catch (err) {
      setLoadError(String(err));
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
      setError(String(err));
    } finally {
      setBusyId(null);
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
      // The request may still have gone out; the refreshed state is the truth.
      setError(String(err));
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
      setError(String(err));
    } finally {
      setTamperBusy(false);
      await refresh();
    }
  }

  if (!snap) {
    return loadError ? (
      <section>
        <p className="error">Could not read the commitment state: {loadError}</p>
        <p className="muted">
          Coding agents stay locked while this is broken. The background enforcer does not depend
          on this window.
        </p>
        <button className="primary" onClick={refresh}>
          Try again
        </button>
      </section>
    ) : (
      <p className="muted">Loading…</p>
    );
  }

  return (
    <section>
      <div className={`gate ${snap.locked ? "locked" : "open"}`}>
        <p className="gate-kicker">Coding agents</p>
        <h1>{snap.locked ? "LOCKED" : "UNLOCKED"}</h1>
        {snap.enforcerError && (
          <p className="warn">
            The background enforcer could not be started, so nothing is blocking coding agents
            right now: {snap.enforcerError}
          </p>
        )}
        {!snap.enforcerRunning && !snap.enforcerError && (
          <p className="warn">Background enforcer is not running. Open Settings and install it.</p>
        )}
        {snap.unregisteredOverrides.length > 0 && (
          <p className="warn">
            {snap.unregisteredOverrides.length} override request(s) have not reached the approval
            server yet. The enforcer keeps retrying. Nothing unlocks until one is approved.
          </p>
        )}
      </div>

      {loadError && <p className="error">{loadError}</p>}
      {error && <p className="error">{error}</p>}

      {snap.tamper && (
        <article className="card">
          <p className="kicker">TAMPER DETECTED</p>
          <h2>Commitment records were changed outside the app</h2>
          <p>{snap.tamper.reason}</p>
          <p className="muted">
            Detected {new Date(snap.tamper.detectedAt).toLocaleString()}. Coding agents stay locked.
            There is no local way to clear this: an accountability contact has to approve it, the
            same as any override.
          </p>
          {snap.tamperOverrideRequested ? (
            <p className="muted">
              Request sent. Waiting for a reply. Reference {snap.tamper.id}.
            </p>
          ) : contacts.length === 0 ? (
            <p className="warn">Add an accountability contact in Settings to ask for a review.</p>
          ) : (
            <form className="override" onSubmit={onTamperOverride}>
              <label>
                Who should review this
                <select
                  required
                  value={tamperContact}
                  onChange={(e) => setTamperContact(e.target.value)}
                >
                  <option value="">Select a contact</option>
                  {contacts.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name} · {c.phone}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                What happened
                <textarea
                  required
                  value={tamperReason}
                  onChange={(e) => setTamperReason(e.target.value)}
                />
              </label>
              <button className="danger" disabled={tamperBusy}>
                Ask them to clear the tamper lock
              </button>
            </form>
          )}
        </article>
      )}

      {snap.commitments.length === 0 ? (
        !snap.tamper && (
          <div className="empty">
            <p>No active commitment.</p>
            <p className="muted">
              Create a task yourself. The app will not invent one. Until then, coding tools are
              unlocked.
            </p>
          </div>
        )
      ) : (
        snap.commitments.map((row) => (
          <article className="card" key={row.id}>
            <p className="kicker">{row.state.replace(/_/g, " ")}</p>
            <h2>{row.task}</h2>
            {row.description && <p>{row.description}</p>}
            {row.deadline && (
              <p className="muted">Deadline {new Date(row.deadline).toLocaleString()}</p>
            )}
            {row.state === "OVERRIDE_REQUESTED" && (
              <p className="muted">
                Waiting for approval. Reply code {row.overrideCode}. Coding stays locked until
                your contact answers.
              </p>
            )}
            {row.state === "OVERRIDE_DENIED" && (
              <p className="warn">Override denied. Do the task, or ask again with a new reason.</p>
            )}

            <label>
              Optional evidence
              <input
                value={evidence[row.id] || row.evidenceValue || ""}
                onChange={(e) =>
                  setEvidence((current) => ({ ...current, [row.id]: e.target.value }))
                }
                placeholder="Note, URL, count, or file path"
              />
            </label>

            <div className="actions">
              <button
                className="primary"
                disabled={busyId === row.id}
                onClick={() => onComplete(row)}
              >
                I completed it
              </button>
              <button
                className="danger"
                disabled={busyId === row.id}
                onClick={() => setOverrideFor(row.id)}
              >
                Request override
              </button>
            </div>

            {overrideFor === row.id && (
              <form className="override" onSubmit={(e) => onOverride(e, row)}>
                <p>
                  You are declaring that you did <strong>not</strong> do the task, and you want
                  access anyway. This will message your accountability contact. Coding stays
                  locked until they approve.
                </p>
                <label>
                  Reason
                  <textarea
                    required
                    value={reason[row.id] || ""}
                    onChange={(e) =>
                      setReason((current) => ({ ...current, [row.id]: e.target.value }))
                    }
                  />
                </label>
                <button className="danger" disabled={busyId === row.id}>
                  Send override request
                </button>
              </form>
            )}
          </article>
        ))
      )}
    </section>
  );
}
