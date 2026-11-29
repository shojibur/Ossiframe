import { localTime } from "@ossiframe/ui";

export function humanBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let v = n;
  let i = -1;
  do {
    v /= 1024;
    i += 1;
  } while (v >= 1024 && i < units.length - 1);
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`;
}

/** `rw-r--r--` from permission bits. */
export function permString(bits: number): string {
  const flags = "rwxrwxrwx";
  let s = "";
  for (let i = 0; i < 9; i++) s += bits & (1 << (8 - i)) ? flags[i] : "-";
  return s;
}

export function octal(bits: number): string {
  return bits.toString(8).padStart(4, "0");
}

export function modified(seconds: number | null): string {
  return seconds === null ? "" : localTime(new Date(seconds * 1000).toISOString());
}
