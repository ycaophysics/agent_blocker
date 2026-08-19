import { useEffect, useState } from "react";
import { api } from "../api";
import type { Commitment } from "../types";

function kind(row: Commitment): "COMPLETED" | "OVERRIDDEN" | "OPEN" {
  if (row.state === "COMPLETED") return "COMPLETED";
  if (row.state === "OVERRIDE_APPROVED") return "OVERRIDDEN";
  return "OPEN";
}

export function History() {
  const [rows, setRows] = useState<Commitment[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .history()
      .then(setRows)
      .catch((err) => setError(String(err)));
  }, []);

  return (
    <section>
      <h1>History</h1>
      <p className="muted">
        Override is never shown as completion. The permanent record keeps the two apart.
      </p>
      {error && <p className="error">{error}</p>}
      {rows.length === 0 && <p className="muted">No commitments yet.</p>}
      <ul className="history">
        {rows.map((row) => {
          const label = kind(row);
          return (
            <li key={row.id} className={`history-item ${label.toLowerCase()}`}>
              <div>
                <p className={`tag ${label.toLowerCase()}`}>{label}</p>
                <h2>{row.task}</h2>
                <p className="muted">Created {new Date(row.createdAt).toLocaleString()}</p>
                {row.deadline && (
                  <p className="muted">Deadline {new Date(row.deadline).toLocaleString()}</p>
                )}
                {row.completedAt && (
                  <p className="muted">
                    Closed {new Date(row.completedAt).toLocaleString()}
                  </p>
                )}
                {row.completionDeclaration && <p>{row.completionDeclaration}</p>}
                {row.sendblueDeliveryStatus && (
                  <p className="muted">Sendblue: {row.sendblueDeliveryStatus}</p>
                )}
                {row.evidenceValue && <p>Evidence: {row.evidenceValue}</p>}
                {row.overrideReason && <p>Override reason: {row.overrideReason}</p>}
                {row.overrideApprover && <p>Approver: {row.overrideApprover}</p>}
                {label === "OVERRIDDEN" && (
                  <p className="warn">This was not a successful completion.</p>
                )}
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
