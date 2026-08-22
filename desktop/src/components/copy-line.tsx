import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useI18n } from "@/i18n";

export function CopyLine({
  name,
  value,
  hint,
}: {
  name: string;
  value: string;
  hint?: string;
}) {
  const [copied, setCopied] = useState(false);
  const { t } = useI18n();

  return (
    <div className="grid gap-1.5 rounded-md border border-border px-3 py-2">
      <div className="flex items-center justify-between gap-2">
        <div className="min-w-0">
          <p className="font-mono text-xs text-muted-foreground">{name}</p>
          {hint ? <p className="text-sm">{hint}</p> : null}
        </div>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={!value}
          onClick={async () => {
            await navigator.clipboard.writeText(value);
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1500);
          }}
        >
          {copied ? t.common.copied : t.common.copy}
        </Button>
      </div>
      <p className="break-all font-mono text-xs text-muted-foreground">
        {value || t.common.createPasswordsFirst}
      </p>
    </div>
  );
}
