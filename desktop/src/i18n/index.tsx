import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { en, type Messages } from "./en";
import { zhCN } from "./zh-CN";

export type Locale = "en" | "zh-CN";

const STORAGE_KEY = "ysnc.locale";

const catalogs: Record<Locale, Messages> = {
  en,
  "zh-CN": zhCN,
};

function readStored(): Locale | null {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    if (value === "en" || value === "zh-CN") return value;
  } catch {
    // Ignore private-mode / missing storage.
  }
  return null;
}

function detectLocale(): Locale {
  const stored = readStored();
  if (stored) return stored;
  const language = navigator.language.toLowerCase();
  const simplified = language === "zh-cn" || language === "zh-hans" || language === "zh-sg"
    || language.startsWith("zh-cn") || language.startsWith("zh-hans");
  return simplified ? "zh-CN" : "en";
}

const LocaleContext = createContext<{
  locale: Locale;
  setLocale: (locale: Locale) => void;
  t: Messages;
} | null>(null);

export function LocaleProvider({ children }: { children: ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(() => {
    const next = detectLocale();
    document.documentElement.lang = next;
    return next;
  });

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const setLocale = (next: Locale) => {
    setLocaleState(next);
    try {
      localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // Preference is best-effort.
    }
    document.documentElement.lang = next;
  };

  const value = useMemo(() => ({ locale, setLocale, t: catalogs[locale] }), [locale]);

  return <LocaleContext.Provider value={value}>{children}</LocaleContext.Provider>;
}

export function useI18n() {
  const ctx = useContext(LocaleContext);
  if (!ctx) throw new Error("useI18n must be used inside LocaleProvider");
  return ctx;
}

export function dateLocale(locale: Locale): string {
  return locale === "zh-CN" ? "zh-CN" : "en-US";
}
