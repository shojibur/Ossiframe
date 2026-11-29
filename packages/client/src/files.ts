// Typed wrappers for the `files_*` IPC commands of the opt-in `ssh-filesystem` module (ADR-0009).
// Mirrors modules/ssh-filesystem/src/commands.rs and crates/ossiframe-desktop/src/files.rs.
//
// This is the only generic file access in Ossiframe. Only the Files page calls it, on the user's own
// actions. Never pass file contents or previews to logging, storage, analytics or the AI copilot.
// Local files are chosen in dialogs the backend opens: no local path is sent or received here.
import { Channel } from "@tauri-apps/api/core";
import { call } from "./call";
export type FilesMode = "readOnly" | "readWrite";
export type FileKind = "file" | "dir" | "symlink" | "other";
export interface FileEntry {
  /** Display name; control characters are escaped. */
  name: string;
  /** `null` when the name cannot be used in a path (not UTF-8 or control characters): show it, but offer no actions. */
  path: string | null;
  kind: FileKind;
  size: number | null;
  /** Seconds since the Unix epoch. */
  modified: number | null;
  /** Permission bits (`mode & 0o7777`). */
  permissions: number | null;
  uid: number | null;
  gid: number | null;
}
export interface FileListing {
  /** Resolved path of the directory. */
  path: string;
  parent: string | null;
  entries: FileEntry[];
  /** Collection stopped at the entry limit. */
  truncated: boolean;
}
export interface FileDetail {
  entry: FileEntry;
  linkTarget: string | null;
}
export interface FilePreview {
  /** `null` for a binary file. */
  text: string | null;
  binary: boolean;
  truncated: boolean;
  size: number | null;
}
export interface FilesInfo {
  home: string;
  user: string;
  mode: FilesMode;
  /** The app was built with write commands. */
  writable: boolean;
  /** The server supports atomic replace, which overwriting on upload needs. */
  atomicReplace: boolean;
}
export type TransferKind = "upload" | "download";
export type TransferState = "running" | "completed" | "cancelled" | "failed" | "interrupted";
export interface TransferInfo {
  id: string;
  serverId: string;
  kind: TransferKind;
  /** File name, not a local path. */
  name: string;
  remotePath: string;
  bytes: number;
  total: number;
  state: TransferState;
  message: string | null;
  /** A remote temporary file that could not be removed. */
  partialPath: string | null;
  startedAt: string;
  finishedAt: string | null;
}
/** Events on a transfer's own channel: any number of `progress`, then one `finished`. */
export type TransferEvent =
  | { kind: "progress"; bytes: number; total: number }
  | { kind: "finished"; transfer: TransferInfo };
export interface UploadSelection {
  token: string;
  name: string;
  size: number;
}
/** Limits enforced again by the backend. */
export const FILES_LIMITS = {
  maxEntries: 10_000,
  previewBytes: 256 * 1024,
  maxTransfersPerServer: 2,
  maxTransfersTotal: 4,
  maxHistory: 50,
  maxNameBytes: 255,
} as const;
function channel(onEvent: (e: TransferEvent) => void): Channel<TransferEvent> {
  const ch = new Channel<TransferEvent>();
  ch.onmessage = onEvent;
  return ch;
}
export const filesApi = {
  /** Home, user and mode. Opens the server's SFTP session on first use. */
  info: (serverId: string) => call<FilesInfo>("files_info", { serverId }),
  list: (serverId: string, path: string) => call<FileListing>("files_list", { serverId, path }),
  stat: (serverId: string, path: string) => call<FileDetail>("files_stat", { serverId, path }),
  preview: (serverId: string, path: string) => call<FilePreview>("files_preview", { serverId, path }),
  /** Builds without write commands refuse `readWrite`. */
  setMode: (serverId: string, mode: FilesMode) => call<FilesMode>("files_set_mode", { serverId, mode }),
  /** Opens a save dialog, then starts the download. Resolves with `null` if the user cancels the dialog. */
  download: (serverId: string, path: string, onEvent: (e: TransferEvent) => void) =>
    call<TransferInfo | null>("files_download", { serverId, path, onEvent: channel(onEvent) }),
  transfers: (serverId: string) => call<TransferInfo[]>("files_transfers", { serverId }),
  cancel: (transferId: string) => call<void>("files_cancel", { transferId }),
  // Write commands: registered only in apps built with the module's `write` feature.
  /** Opens a file dialog. Resolves with `null` if the user cancels it. */
  pickUpload: () => call<UploadSelection | null>("files_pick_upload"),
  /** `overwrite` replaces an existing file atomically; ask the user first. */
  upload: (serverId: string, dir: string, token: string, overwrite: boolean, onEvent: (e: TransferEvent) => void) =>
    call<TransferInfo>("files_upload", { serverId, dir, token, overwrite, onEvent: channel(onEvent) }),
  mkdir: (serverId: string, dir: string, name: string) => call<string>("files_mkdir", { serverId, dir, name }),
  /** Rename (same `toDir`) or move (other `toDir`). Never overwrites. */
  rename: (serverId: string, from: string, toDir: string, toName: string) =>
    call<string>("files_rename", { serverId, from, toDir, toName }),
  /** `confirm` is the entry name the user typed. */
  remove: (serverId: string, path: string, confirm: string) => call<void>("files_delete", { serverId, path, confirm }),
};
