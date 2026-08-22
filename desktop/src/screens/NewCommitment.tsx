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
import { useI18n } from "@/i18n";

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
  const { t } = useI18n();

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
      setError(formatError(err, t));
    } finally {
      setBusy(false);
    }
  }

  const missingContact = contacts.length === 0;

  return (
    <section className="grid max-w-xl gap-6">
      <div>
        <h1 className="text-3xl font-medium tracking-tight">{t.newTask.title}</h1>
        <p className="mt-1 text-sm text-muted-foreground">
          {t.newTask.intro}
        </p>
      </div>
      {missingContact && (
        <Alert>
          <AlertTitle>{t.newTask.noContactTitle}</AlertTitle>
          <AlertDescription>{t.newTask.noContactBody}</AlertDescription>
          {onNeedContact && (
            <Button className="mt-3" size="lg" type="button" onClick={onNeedContact}>
              {t.newTask.openSetup}
            </Button>
          )}
        </Alert>
      )}
      {error && (
        <Alert variant="destructive">
          <AlertTitle>{t.newTask.createFailed}</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      <form className="grid gap-4" onSubmit={onSubmit}>
        <Field id="task" label={t.newTask.task}>
          <Input
            id="task"
            className="h-10"
            required
            value={task}
            onChange={(e) => setTask(e.target.value)}
            placeholder={t.newTask.taskPlaceholder}
          />
        </Field>
        <Field id="description" label={t.newTask.description}>
          <Textarea
            id="description"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
          />
        </Field>
        <Field id="deadline" label={t.newTask.deadline}>
          <Input
            id="deadline"
            className="h-10"
            type="datetime-local"
            value={deadline}
            onChange={(e) => setDeadline(e.target.value)}
          />
        </Field>
        <Field label={t.newTask.whoGetsText}>
          <Select value={contactId} onValueChange={setContactId} required>
            <SelectTrigger className="h-10 w-full">
              <SelectValue placeholder={t.common.selectEllipsis} />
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
        <Field label={t.newTask.evidence}>
          <Select
            value={evidenceKind}
            onValueChange={(value) => setEvidenceKind(value as EvidenceKind)}
          >
            <SelectTrigger className="h-10 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="none">{t.evidence.none}</SelectItem>
              <SelectItem value="note">{t.evidence.note}</SelectItem>
              <SelectItem value="numeric">{t.evidence.numeric}</SelectItem>
              <SelectItem value="url">{t.evidence.url}</SelectItem>
              <SelectItem value="screenshot">{t.evidence.screenshot}</SelectItem>
              <SelectItem value="file">{t.evidence.file}</SelectItem>
            </SelectContent>
          </Select>
        </Field>
        {evidenceKind !== "none" && (
          <Field id="evidence-value" label={t.newTask.expectedEvidence}>
            <Input
              id="evidence-value"
              className="h-10"
              value={evidenceValue}
              onChange={(e) => setEvidenceValue(e.target.value)}
              placeholder={t.newTask.evidenceValuePlaceholder}
            />
          </Field>
        )}
        <Field label={t.newTask.recurrence}>
          <Select
            value={recurrence}
            onValueChange={(value) => setRecurrence(value as Recurrence)}
          >
            <SelectTrigger className="h-10 w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="none">{t.recurrence.none}</SelectItem>
              <SelectItem value="weekday">{t.recurrence.weekday}</SelectItem>
              <SelectItem value="morning">{t.recurrence.morning}</SelectItem>
            </SelectContent>
          </Select>
        </Field>
        <Button size="lg" disabled={busy || missingContact || !contactId}>
          {t.newTask.lockTools}
        </Button>
      </form>
    </section>
  );
}
