import type { ReactNode } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Alert, AlertAction, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { setupComplete, setupProgress, type SetupStep } from "@/lib/setup";
import { cn } from "@/lib/utils";
import { useI18n, type Locale } from "@/i18n";

export type Screen = "setup" | "today" | "new" | "history" | "settings";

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
  const { t, locale, setLocale } = useI18n();
  const complete = setupComplete(setupSteps);
  const progress = setupProgress(setupSteps);
  const status = locked ? t.status.locked : complete ? t.status.open : t.status.notReady;
  const nav = [
    { id: "today" as const, label: t.nav.home },
    { id: "new" as const, label: t.nav.newTask },
    { id: "history" as const, label: t.nav.past },
    { id: "settings" as const, label: t.nav.settings },
  ];

  return (
    <div className="mx-auto flex min-h-screen max-w-3xl flex-col px-6 pt-6 pb-16">
      <header className="mb-8 flex flex-col gap-4 border-b border-border pb-5">
        <div className="flex items-center justify-between gap-4">
          <p className="text-sm font-medium tracking-wide text-muted-foreground">{t.brand}</p>
          <div className="flex flex-col items-end gap-2">
            <Badge
              variant={locked ? "destructive" : complete ? "outline" : "secondary"}
              className={cn(
                "rounded-md",
                !locked && complete && "border-unlocked text-unlocked",
              )}
            >
              {status}
            </Badge>
            <Select value={locale} onValueChange={(value) => setLocale(value as Locale)}>
              <SelectTrigger
                aria-label={t.language.label}
                size="sm"
                className="h-9 min-h-9 border-transparent bg-transparent px-2 text-xs text-muted-foreground shadow-none dark:bg-transparent dark:hover:bg-muted/40"
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent align="end">
                <SelectItem value="en">{t.language.en}</SelectItem>
                <SelectItem value="zh-CN">{t.language.zhCN}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>
        <nav aria-label={t.nav.main} className="flex flex-wrap gap-1">
          {!complete && (
            <Button
              type="button"
              size="lg"
              variant={screen === "setup" ? "default" : "outline"}
              onClick={() => onScreen("setup")}
            >
              {t.nav.getStarted}
              <Badge variant="secondary">
                {progress.done}/{progress.total}
              </Badge>
            </Button>
          )}
          {nav.map((item) => (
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
            <AlertTitle>{t.shell.notReadyTitle}</AlertTitle>
            <AlertDescription>
              {t.shell.notReadyBody(progress.done, progress.total)}
            </AlertDescription>
            <AlertAction>
              <Button size="sm" onClick={() => onScreen("setup")}>
                {t.shell.finishSetup}
              </Button>
            </AlertAction>
          </Alert>
        )}
      </header>
      <main className="flex min-w-0 flex-1 flex-col">{children}</main>
    </div>
  );
}
