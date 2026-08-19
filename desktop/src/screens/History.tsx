import { useEffect, useState } from "react";
import { api } from "../api";
import type { Commitment } from "../types";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { formatError, formatWhen } from "@/lib/format";

function kind(row: Commitment): "COMPLETED" | "OVERRIDDEN" | "OPEN" {
  if (row.state === "COMPLETED") return "COMPLETED";
  if (row.state === "OVERRIDE_APPROVED") return "OVERRIDDEN";
  return "OPEN";
}

export function History() {
  const [rows, setRows] = useState<Commitment[]>([]);
  const [error, setError] = useState("");
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    api
      .history()
      .then(setRows)
      .catch((err) => setError(formatError(err)))
      .finally(() => setLoaded(true));
  }, []);

  return (
    <section className="grid gap-6">
      <div>
        <h1 className="text-3xl font-medium tracking-tight">History</h1>
        <p className="mt-1 text-sm text-muted-foreground">
          Override is never shown as completion.
        </p>
      </div>
      {error && (
        <Alert variant="destructive">
          <AlertTitle>Could not load history</AlertTitle>
          <AlertDescription>{error}</AlertDescription>
        </Alert>
      )}
      {loaded && rows.length === 0 && (
        <div className="rounded-lg border border-dashed border-border px-5 py-8">
          <h2 className="text-lg font-medium">No commitments yet</h2>
          <p className="mt-1 text-sm text-muted-foreground">Create one from New when you are ready to lock.</p>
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
                  {label}
                </Badge>
                <h2 className="text-base font-medium">{row.task}</h2>
              </div>
              <p className="text-sm text-muted-foreground">Created {formatWhen(row.createdAt)}</p>
              {row.deadline && (
                <p className="text-sm text-muted-foreground">Deadline {formatWhen(row.deadline)}</p>
              )}
              {row.completedAt && (
                <p className="text-sm text-muted-foreground">Closed {formatWhen(row.completedAt)}</p>
              )}
              {row.completionDeclaration && <p className="text-sm">{row.completionDeclaration}</p>}
              {row.sendblueDeliveryStatus && (
                <p className="font-mono text-sm text-muted-foreground">
                  Sendblue: {row.sendblueDeliveryStatus}
                </p>
              )}
              {row.evidenceValue && <p className="text-sm">Evidence: {row.evidenceValue}</p>}
              {row.overrideReason && <p className="text-sm">Override reason: {row.overrideReason}</p>}
              {row.overrideApprover && <p className="text-sm">Approver: {row.overrideApprover}</p>}
              {label === "OVERRIDDEN" && (
                <p className="text-sm text-destructive">This was not a successful completion.</p>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
