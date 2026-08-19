import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { Contact, EvidenceKind, Recurrence } from "../types";

export function NewCommitment({ onCreated }: { onCreated: () => void }) {
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [task, setTask] = useState("");
  const [description, setDescription] = useState("");
  const [deadline, setDeadline] = useState("");
  const [contactId, setContactId] = useState("");
  const [evidenceKind, setEvidenceKind] = useState<EvidenceKind>("none");
  const [evidenceValue, setEvidenceValue] = useState("");
  const [recurrence, setRecurrence] = useState<Recurrence>("none");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.contacts().then((rows) => {
      setContacts(rows);
      if (rows[0]) setContactId(rows[0].id);
    });
  }, []);

  async function onSubmit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await api.createCommitment({
        task,
        description,
        deadline: deadline ? new Date(deadline).toISOString() : null,
        contactId,
        evidenceKind,
        evidenceValue: evidenceValue || null,
        recurrence,
      });
      setTask("");
      setDescription("");
      setDeadline("");
      setEvidenceValue("");
      onCreated();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section>
      <h1>New commitment</h1>
      <p className="muted">
        You write the task. The app will not invent one. Creating it locks coding agents
        immediately.
      </p>
      {contacts.length === 0 && (
        <p className="warn">Add an accountability contact in Settings first.</p>
      )}
      {error && <p className="error">{error}</p>}
      <form className="stack" onSubmit={onSubmit}>
        <label>
          Task
          <input
            required
            value={task}
            onChange={(e) => setTask(e.target.value)}
            placeholder="Send 5 cold outreach messages"
          />
        </label>
        <label>
          Description
          <textarea
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Optional detail"
          />
        </label>
        <label>
          Deadline
          <input
            type="datetime-local"
            value={deadline}
            onChange={(e) => setDeadline(e.target.value)}
          />
        </label>
        <label>
          Accountability contact
          <select
            required
            value={contactId}
            onChange={(e) => setContactId(e.target.value)}
          >
            <option value="">Select…</option>
            {contacts.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name} ({c.phone})
              </option>
            ))}
          </select>
        </label>
        <label>
          Evidence (optional)
          <select
            value={evidenceKind}
            onChange={(e) => setEvidenceKind(e.target.value as EvidenceKind)}
          >
            <option value="none">None</option>
            <option value="note">Note</option>
            <option value="numeric">Numeric result</option>
            <option value="url">URL</option>
            <option value="screenshot">Screenshot path</option>
            <option value="file">File path</option>
          </select>
        </label>
        {evidenceKind !== "none" && (
          <label>
            Expected or attached evidence
            <input
              value={evidenceValue}
              onChange={(e) => setEvidenceValue(e.target.value)}
              placeholder="10 emails sent"
            />
          </label>
        )}
        <label>
          Recurrence
          <select
            value={recurrence}
            onChange={(e) => setRecurrence(e.target.value as Recurrence)}
          >
            <option value="none">Does not repeat</option>
            <option value="weekday">Every weekday before coding</option>
            <option value="morning">Every morning before unlocking tools</option>
          </select>
        </label>
        <button className="primary" disabled={busy || !contacts.length}>
          Activate commitment
        </button>
      </form>
    </section>
  );
}
