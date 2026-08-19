import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";

export function WhereFrom({ children }: { children: ReactNode }) {
  return (
    <Collapsible>
      <CollapsibleTrigger asChild>
        <Button variant="link" className="h-auto px-0 text-sm">
          Where do I get this?
        </Button>
      </CollapsibleTrigger>
      <CollapsibleContent className="mt-2 text-sm leading-relaxed text-muted-foreground">
        {children}
      </CollapsibleContent>
    </Collapsible>
  );
}
