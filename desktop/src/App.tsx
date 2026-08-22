import { useEffect, useRef, useState } from "react";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Toaster } from "@/components/ui/sonner";
import { AppShell, type Screen } from "@/components/app-shell";
import { LocaleProvider } from "@/i18n";
import { History } from "./screens/History";
import { NewCommitment } from "./screens/NewCommitment";
import { SettingsScreen } from "./screens/Settings";
import { SetupScreen } from "./screens/Setup";
import { Today } from "./screens/Today";
import { api } from "./api";
import { evaluateSetup, type SetupStep } from "@/lib/setup";

function App() {
  const [screen, setScreen] = useState<Screen>("today");
  const [todayKey, setTodayKey] = useState(0);
  const [locked, setLocked] = useState(false);
  const [setupSteps, setSetupSteps] = useState<SetupStep[]>(() =>
    evaluateSetup(null, 0, false),
  );
  const routed = useRef(false);

  async function refreshChrome() {
    const [settings, contacts, today] = await Promise.all([
      api.settings(),
      api.contacts(),
      api.today(),
    ]);
    setLocked(today.locked);
    setSetupSteps(evaluateSetup(settings, contacts.length, today.enforcerRunning));
    return { settings, contacts, today };
  }

  useEffect(() => {
    refreshChrome()
      .then(({ settings, contacts, today }) => {
        if (routed.current) return;
        routed.current = true;
        const steps = evaluateSetup(settings, contacts.length, today.enforcerRunning);
        if (steps.some((step) => !step.done)) setScreen("setup");
      })
      .catch(() => {
        routed.current = true;
      });
    const timer = window.setInterval(() => {
      refreshChrome().catch(() => undefined);
    }, 4000);
    return () => window.clearInterval(timer);
  }, []);

  return (
    <LocaleProvider>
      <TooltipProvider>
        <AppShell
          screen={screen}
          onScreen={setScreen}
          locked={locked}
          setupSteps={setupSteps}
        >
          {screen === "setup" && (
            <SetupScreen
              onFinished={() => {
                refreshChrome().catch(() => undefined);
                setScreen("today");
              }}
              onChanged={() => {
                refreshChrome().catch(() => undefined);
              }}
            />
          )}
          {screen === "today" && <Today key={todayKey} />}
          {screen === "new" && (
            <NewCommitment
              onCreated={() => {
                setTodayKey((n) => n + 1);
                setScreen("today");
              }}
              onNeedContact={() => setScreen("setup")}
            />
          )}
          {screen === "history" && <History />}
          {screen === "settings" && (
            <SettingsScreen onChanged={() => refreshChrome().catch(() => undefined)} />
          )}
        </AppShell>
        <Toaster />
      </TooltipProvider>
    </LocaleProvider>
  );
}

export default App;
