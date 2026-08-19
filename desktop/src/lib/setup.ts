import type { AppSettings } from "@/types";

export type SetupStepId =
  | "mode"
  | "name"
  | "contact"
  | "sendblue"
  | "backend"
  | "enforcer";

export interface SetupStep {
  id: SetupStepId;
  title: string;
  done: boolean;
  detail: string;
}

export function isAccountable(settings: AppSettings | null | undefined): boolean {
  return settings?.lockMode === "accountable";
}

export function evaluateSetup(
  settings: AppSettings | null,
  contactCount: number,
  enforcerRunning: boolean,
): SetupStep[] {
  if (!settings?.lockModeChosen) {
    return [
      {
        id: "mode",
        title: "If you give up",
        done: false,
        detail: "Whether they have to reply",
      },
    ];
  }

  const named = Boolean(settings.displayName.trim());
  const sendblueReady = Boolean(
    settings.sendblueConfigured && settings.sendblueFromNumber.trim(),
  );
  const backendReady = Boolean(
    settings.backendUrl.trim() &&
      settings.backendClientTokenConfigured &&
      settings.overrideSigningSecretConfigured,
  );

  const steps: SetupStep[] = [
    {
      id: "name",
      title: "You",
      done: named,
      detail: "Your name on the texts",
    },
    {
      id: "contact",
      title: "Your person",
      done: contactCount > 0,
      detail: "Who gets a text when you finish",
    },
    {
      id: "sendblue",
      title: "Texts",
      done: sendblueReady,
      detail: "The account that sends the texts",
    },
  ];

  if (settings.lockMode === "accountable") {
    steps.push({
      id: "backend",
      title: "Yes/no website",
      done: backendReady,
      detail: "Where their reply is recorded",
    });
  }

  steps.push({
    id: "enforcer",
    title: "Stay locked",
    done: enforcerRunning,
    detail: "Keeps blocking if you quit this window",
  });

  return steps;
}

export function setupComplete(steps: SetupStep[]): boolean {
  return steps.every((step) => step.done);
}

export function setupProgress(steps: SetupStep[]): { done: number; total: number } {
  return { done: steps.filter((s) => s.done).length, total: steps.length };
}
