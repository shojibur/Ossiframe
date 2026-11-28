import { useCallback, useSyncExternalStore } from "react";

export type ThemePreference = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

const KEY = "ossiframe.theme";
const QUERY = "(prefers-color-scheme: dark)";
const listeners = new Set<() => void>();

function readPreference(): ThemePreference {
  try {
    const v = window.localStorage.getItem(KEY);
    return v === "light" || v === "dark" || v === "system" ? v : "system";
  } catch {
    return "system";
  }
}

function systemDark(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia(QUERY).matches;
}

function resolve(pref: ThemePreference): ResolvedTheme {
  return pref === "system" ? (systemDark() ? "dark" : "light") : pref;
}

function apply(pref: ThemePreference): void {
  const resolved = resolve(pref);
  document.documentElement.setAttribute("data-theme", resolved);
}

let current: ThemePreference | null = null;
const preference = (): ThemePreference => (current ??= readPreference());

/** Call once before the first render so the page never flashes the wrong theme. */
export function applyStoredTheme(): void {
  current = readPreference();
  apply(current);
  if (typeof window.matchMedia === "function") {
    window.matchMedia(QUERY).addEventListener("change", () => {
      if (preference() === "system") apply("system");
      listeners.forEach((l) => l());
    });
  }
}

function setPreference(pref: ThemePreference): void {
  current = pref;
  try {
    window.localStorage.setItem(KEY, pref);
  } catch {
    // The choice then lasts for this session only.
  }
  apply(pref);
  listeners.forEach((l) => l());
}

function subscribe(l: () => void): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}

/** Theme preference (System, Light or Dark), the theme in effect, and a setter. Saved in localStorage. */
export function useTheme(): { preference: ThemePreference; resolved: ResolvedTheme; setPreference: (p: ThemePreference) => void } {
  const pref = useSyncExternalStore(subscribe, preference, () => "system" as ThemePreference);
  const dark = useSyncExternalStore(subscribe, () => resolve(pref) === "dark", () => false);
  const set = useCallback((p: ThemePreference) => setPreference(p), []);
  return { preference: pref, resolved: dark ? "dark" : "light", setPreference: set };
}
