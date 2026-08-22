import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { useI18n } from "@/i18n";

export function WhereFrom({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  return (
    <Collapsible>
      <CollapsibleTrigger asChild>
        <Button variant="link" className="h-auto px-0 text-sm">
          {t.common.whereFrom}
        </Button>
      </CollapsibleTrigger>
      <CollapsibleContent className="mt-2 text-sm leading-relaxed text-muted-foreground">
        {children}
      </CollapsibleContent>
    </Collapsible>
  );
}
