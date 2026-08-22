import { useEffect, useState } from "react";
import { api } from "../api";
import type { Commitment } from "../types";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { formatError, formatWhen } from "@/lib/format";
import { dateLocale, useI18n } from "@/i18n";

function kind(row: Commitment): "COMPLETED" | "OVERRIDDEN" | "OPEN" {
  if (row.state === "COMPLETED") return "COMPLETED";
  if (row.state === "OVERRIDE_APPROVED") return "OVERRIDDEN";
  return "OPEN";
}

export function History() {
  const { t, locale } = useI18n();
  const when = (iso: string | null | undefined) => formatWhen(iso, dateLocale(locale));
  const [rows, setRows] = useState<Commitment[]>([]);
  const [error, setError] = useState("");
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    api
      .history()
      .then(setRows)
      .catch((err) => setError(formatError(err, t)))
      .finally(() => setLoaded(true));
  }, []);

  return (
    <section className="grid gap-6">
      <div>
        <h1 className="text-3xl font-medium tracking-tight">{t.history.title}</h1>
        <p className="mt-1 text-sm text-muted-foreground">
          {t.history.intro}
        </p>
      </div>
      {error && (
        <Alert variant="destructive">
          <AlertTitle>{t.history.loadFailed}</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      {loaded && rows.length === 0 && (
        <div className="rounded-lg border border-dashed border-border px-5 py-8">
          <h2 className="text-lg font-medium">{t.history.emptyTitle}</h2>
          <p className="mt-1 text-sm text-muted-foreground">{t.history.emptyBody}</p>
        </div>
      )}
      <ul className="grid gap-0">
        {rows.map((row) => {
          const label = kind(row);
          return (
            <li key={row.id} className="grid gap-2 border-b border-border py-4">
              <div className="flex flex-wrap items-center gap-2">
                <Badge
                  variant={
                    label === "COMPLETED"
                      ? "outline"
                      : label === "OVERRIDDEN"
                        ? "destructive"
                        : "secondary"
                  }
                  className="rounded-md font-mono"
                >
                  {t.historyKind[label]}
                </Badge>
                <h2 className="text-base font-medium">{row.task}</h2>
              </div>
              <p className="text-sm text-muted-foreground">{t.history.created(when(row.createdAt))}</p>
              {row.deadline && (
                <p className="text-sm text-muted-foreground">{t.history.deadline(when(row.deadline))}</p>
              )}
              {row.completedAt && (
                <p className="text-sm text-muted-foreground">{t.history.closed(when(row.completedAt))}</p>
              )}
              {row.completionDeclaration && <p className="text-sm">{row.completionDeclaration}</p>}
              {row.sendblueDeliveryStatus && (
                <p className="font-mono text-sm text-muted-foreground">
                  {t.history.sendblue(row.sendblueDeliveryStatus)}
                </p>
              )}
              {row.evidenceValue && <p className="text-sm">{t.history.evidence(row.evidenceValue)}</p>}
              {row.overrideReason && <p className="text-sm">{t.history.overrideReason(row.overrideReason)}</p>}
              {row.overrideApprover && <p className="text-sm">{t.history.approver(row.overrideApprover)}</p>}
              {label === "OVERRIDDEN" && (
                <p className="text-sm text-destructive">{t.history.notCompletion}</p>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
