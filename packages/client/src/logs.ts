// Typed wrappers for the `linux-logs` operations and the `logs_save` command.
// Mirrors modules/linux-logs/src/{journal,file,commands}.rs. Keep in sync with the Rust definitions.
//
// `LogPosition` numbers are JSON numbers. Device and inode values above 2^53 would lose
// precision in JavaScript; a mismatch is read as "rotated", which only repeats a read.
import { api } from "./api";
import { call } from "./call";

export type JournalSince = "15m" | "1h" | "6h" | "24h" | "7d";

export interface JournalArgs {
  unit?: string;
  /** 0 (emergency) to 7 (debug); shows this level and more severe ones. */
  priority?: number;
  since?: JournalSince;
  /** 1 to 200 characters, no control characters. A case-insensitive pattern for journalctl. */
  grep?: string;
  /** 1 to 1000. */
  lines: number;
  /** From the previous result. Continues after it. */
  cursor?: string;
}

export interface JournalResult {
  observedAt: string;
  available: boolean;
  message: string | null;
  hint: string | null;
  lines: string[];
  cursor: string | null;
  /** Lines were cut or older pending lines were dropped. */
  truncated: boolean;
  /** The previous cursor was no longer valid; the last lines were read instead. */
  gap: boolean;
  limitations: string[];
}

export type LogFileSource = "nginx-access" | "nginx-error" | "php-fpm" | "mysql-error";

export interface LogPosition {
  dev: number;
  ino: number;
  offset: number;
}

export interface LogFileArgs {
  source: LogFileSource;
  /** 1 to 1000, first read only. */
  lines?: number;
  /** From the previous result. Continues after it. */
  position?: LogPosition;
}

export interface LogFileResult {
  observedAt: string;
  available: boolean;
  message: string | null;
  hint: string | null;
  lines: string[];
  position: LogPosition | null;
  /** The file was rotated or truncated since `position`. */
  rotated: boolean;
  /** Bytes pending that were not read (more than 256 KiB was waiting). */
  skippedBytes: number;
  truncated: boolean;
  limitations: string[];
}

const MODULE = "linux-logs";

export const logsApi = {
  /** The user's explicit "Load". Waits for other work on the server. */
  journal: (serverId: string, args: JournalArgs) =>
    api.runOperation<JournalResult>(serverId, MODULE, "journal", args),
  /** Live tail. Resolves `null` when skipped because other work on the server goes first. */
  pollJournal: (serverId: string, args: JournalArgs) =>
    api.pollOperation<JournalResult>(serverId, MODULE, "journal", args),
  file: (serverId: string, args: LogFileArgs) =>
    api.runOperation<LogFileResult>(serverId, MODULE, "file", args),
  pollFile: (serverId: string, args: LogFileArgs) =>
    api.pollOperation<LogFileResult>(serverId, MODULE, "file", args),
  /**
   * Saves text where the user chooses in a native dialog that Rust opens. Resolves `false` when
   * the user cancels. `fileName` is only the default name: 1 to 80 of `A-Za-z0-9._-`, ending in `.log`.
   * The text is limited to 4 MiB.
   */
  save: (fileName: string, text: string) => call<boolean>("logs_save", { fileName, text }),
};
