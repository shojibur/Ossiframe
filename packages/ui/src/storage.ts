import { useCallback, useState } from "react";

/** Reads a JSON value saved under `key`. Returns `fallback` when missing, malformed or rejected. */
export function readStored<T>(key: string, fallback: T, valid: (v: unknown) => v is T): T {
  try {
    const raw = window.localStorage.getItem(key);
    if (raw === null) return fallback;
    const v: unknown = JSON.parse(raw);
    return valid(v) ? v : fallback;
  } catch {
    return fallback;
  }
}

export function writeStored(key: string, value: unknown): void {
  try {
    window.localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Storage can be unavailable. The setting then lasts for this session only.
  }
}

/** `useState` that also saves to localStorage. Only UI preferences belong here, never data or secrets. */
export function useStored<T>(key: string, fallback: T, valid: (v: unknown) => v is T): [T, (next: T | ((prev: T) => T)) => void] {
  const [value, setValue] = useState<T>(() => readStored(key, fallback, valid));
  const set = useCallback(
    (next: T | ((prev: T) => T)) => {
      setValue((prev) => {
        const v = typeof next === "function" ? (next as (p: T) => T)(prev) : next;
        writeStored(key, v);
        return v;
      });
    },
    [key],
  );
  return [value, set];
}

export const isBoolean = (v: unknown): v is boolean => typeof v === "boolean";
export const isStringOrNull = (v: unknown): v is string | null => v === null || typeof v === "string";
export const isRecord = <V,>(check: (x: unknown) => x is V) =>
  (v: unknown): v is Record<string, V> =>
    typeof v === "object" && v !== null && !Array.isArray(v) && Object.values(v).every(check);
