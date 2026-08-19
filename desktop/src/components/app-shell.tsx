import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Alert, AlertAction, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { setupComplete, setupProgress, type SetupStep } from "@/lib/setup";
import { cn } from "@/lib/utils";

export type Screen = "setup" | "today" | "new" | "history" | "settings";

const NAV: { id: Screen; label: string }[] = [
  { id: "today", label: "Home" },
  { id: "new", label: "New task" },
  { id: "history", label: "Past" },
  { id: "settings", label: "Settings" },
];

export function AppShell({
  screen,
  onScreen,
  locked,
  setupSteps,
  children,
}: {
  screen: Screen;
  onScreen: (screen: Screen) => void;
  locked: boolean;
  setupSteps: SetupStep[];
  children: ReactNode;
}) {
  const complete = setupComplete(setupSteps);
  const progress = setupProgress(setupSteps);
  const status = locked ? "Locked" : complete ? "Open" : "Not ready";

  return (
    <div className="mx-auto flex min-h-screen max-w-3xl flex-col px-6 pt-6 pb-16">
      <header className="mb-8 flex flex-col gap-4 border-b border-border pb-5">
        <div className="flex items-center justify-between gap-4">
          <p className="text-sm font-medium tracking-wide text-muted-foreground">You Shall Not Code</p>
          <Badge
            variant={locked ? "destructive" : complete ? "outline" : "secondary"}
            className={cn(
              "rounded-md",
              !locked && complete && "border-unlocked text-unlocked",
            )}
          >
            {status}
          </Badge>
        </div>
        <nav aria-label="Main" className="flex flex-wrap gap-1">
          {!complete && (
            <Button
              type="button"
              size="lg"
              variant={screen === "setup" ? "default" : "outline"}
              onClick={() => onScreen("setup")}
            >
              Get started
              <Badge variant="secondary">
                {progress.done}/{progress.total}
              </Badge>
            </Button>
          )}
          {NAV.map((item) => (
            <Button
              key={item.id}
              type="button"
              size="lg"
              variant={screen === item.id ? "default" : "ghost"}
              aria-current={screen === item.id ? "page" : undefined}
              onClick={() => onScreen(item.id)}
            >
              {item.label}
            </Button>
          ))}
        </nav>
        {!complete && screen !== "setup" && (
          <Alert>
            <AlertTitle>Not ready to block yet</AlertTitle>
            <AlertDescription>
              {progress.done} of {progress.total} setup steps are done. Coding tools can still run.
            </AlertDescription>
            <AlertAction>
              <Button size="sm" onClick={() => onScreen("setup")}>
                Finish setup
              </Button>
            </AlertAction>
          </Alert>
        )}
      </header>
      <main className="flex min-w-0 flex-1 flex-col">{children}</main>
    </div>
  );
}
