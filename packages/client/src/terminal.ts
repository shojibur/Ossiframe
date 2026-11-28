// Typed wrappers for the `terminal_*` IPC commands of the opt-in `ssh-terminal` module (ADR-0008).
// Mirrors modules/ssh-terminal/src/commands.rs and crates/ossiframe-desktop/src/terminal.rs.
//
// This is the only generic shell in Ossiframe. Only the terminal view calls it, with the user's own
// keystrokes and pastes. Never pass terminal data to logging, storage, analytics or the AI copilot.
import { Channel } from "@tauri-apps/api/core";
import { call } from "./call";

export type TerminalCloseReason = "exited" | "disconnected" | "identityChanged" | "closedByUser" | "error";

/** Messages on a session's own channel: `opened` first, any number of `data`, then one `closed`. */
export type TerminalMessage =
  | { kind: "opened"; user: string; operationActive: boolean }
  /** Base64 of raw bytes. They can end inside a UTF-8 sequence, so decode with a streaming TextDecoder. */
  | { kind: "data"; data: string }
  | { kind: "closed"; reason: TerminalCloseReason; exitCode: number | null };

export interface TerminalInfo {
  sessionId: string;
  openedAt: string;
}

/** Limits enforced again by the backend. */
export const TERMINAL_LIMITS = { maxCols: 500, maxRows: 200, maxWriteBytes: 64 * 1024, maxPerServer: 4 } as const;

export const terminalApi = {
  /** Opens a shell on a connected server. `onMessage` receives this session's messages only. Resolves with the session id. */
  open: (serverId: string, cols: number, rows: number, onMessage: (m: TerminalMessage) => void) => {
    const onEvent = new Channel<TerminalMessage>();
    onEvent.onmessage = onMessage;
    return call<string>("terminal_open", { serverId, cols, rows, onEvent });
  },
  /** Text typed or pasted by the user, at most 64 KiB (UTF-8) per call. */
  write: (sessionId: string, data: string) => call<void>("terminal_write", { sessionId, data }),
  /** Reports output bytes xterm has finished writing; the backend pauses output while too much is outstanding. */
  ack: (sessionId: string, bytes: number) => call<void>("terminal_ack", { sessionId, bytes }),
  resize: (sessionId: string, cols: number, rows: number) => call<void>("terminal_resize", { sessionId, cols, rows }),
  close: (sessionId: string) => call<void>("terminal_close", { sessionId }),
  list: (serverId: string) => call<TerminalInfo[]>("terminal_list", { serverId }),
};
