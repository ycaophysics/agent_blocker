import { FormEvent, useEffect, useState } from "react";
import { api } from "../api";
import type { Contact, EvidenceKind, Recurrence } from "../types";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Field } from "@/components/field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { formatError } from "@/lib/format";

export function NewCommitment({
  onCreated,
  onNeedContact,
}: {
  onCreated: () => void;
  onNeedContact?: () => void;
}) {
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
      setError(formatError(err));
    } finally {
      setBusy(false);
    }
  }

  const missingContact = contacts.length === 0;

  return (
    <section className="grid max-w-xl gap-6">
      <div>
        <h1 className="text-3xl font-medium tracking-tight">New task</h1>
        <p className="mt-1 text-sm text-muted-foreground">
          Creating it locks coding tools immediately. When you finish, they get a text.
        </p>
      </div>
      {missingContact && (
        <Alert>
          <AlertTitle>No one to text</AlertTitle>
          <AlertDescription>Add who gets a message when you finish.</AlertDescription>
          {onNeedContact && (
            <Button className="mt-3" size="lg" type="button" onClick={onNeedContact}>
              Open setup
            </Button>
          )}
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertTitle>Could not create</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      <form className="grid gap-4" onSubmit={onSubmit}>
        <Field id="task" label="Task">
          <Input
            id="task"
            className="h-10"
            required
            value={task}
            onChange={(e) => setTask(e.target.value)}
            placeholder="Send 5 cold outreach messages"
          />
        </Field>
        <Field id="description" label="Description">
          <Textarea
            id="description"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
          />
        </Field>
        <Field id="deadline" label="Deadline">
          <Input
            id="deadline"
            className="h-10"
            type="datetime-local"
            value={deadline}
            onChange={(e) => setDeadline(e.target.value)}
          />
        </Field>
        <Field label="Who gets a text when you finish">
          <Select value={contactId} onValueChange={setContactId} required>
            <SelectTrigger className="h-10 w-full">
              <SelectValue placeholder="Select…" />
            </SelectTrigger>
            <SelectContent>
              {contacts.map((c) => (
                <SelectItem key={c.id} value={c.id}>
                  {c.name} ({c.phone})
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        <Field label="Evidence">
          <Select
            value={evidenceKind}
            onValueChange={(value) => setEvidenceKind(value as EvidenceKind)}
          >
            <SelectTrigger className="h-10 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="none">None</SelectItem>
              <SelectItem value="note">Note</SelectItem>
              <SelectItem value="numeric">Numeric result</SelectItem>
              <SelectItem value="url">URL</SelectItem>
              <SelectItem value="screenshot">Screenshot path</SelectItem>
              <SelectItem value="file">File path</SelectItem>
            </SelectContent>
          </Select>
        </Field>
        {evidenceKind !== "none" && (
          <Field id="evidence-value" label="Expected or attached evidence">
            <Input
              id="evidence-value"
              className="h-10"
              value={evidenceValue}
              onChange={(e) => setEvidenceValue(e.target.value)}
              placeholder="10 emails sent"
            />
          </Field>
        )}
        <Field label="Recurrence">
          <Select
            value={recurrence}
            onValueChange={(value) => setRecurrence(value as Recurrence)}
          >
            <SelectTrigger className="h-10 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="none">Does not repeat</SelectItem>
              <SelectItem value="weekday">Every weekday before coding</SelectItem>
              <SelectItem value="morning">Every morning before unlocking tools</SelectItem>
            </SelectContent>
          </Select>
        </Field>
        <Button size="lg" disabled={busy || missingContact || !contactId}>
          Lock tools
        </Button>
      </form>
    </section>
  );
}
