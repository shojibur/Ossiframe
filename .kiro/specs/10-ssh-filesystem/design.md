# Design Document: SSH Filesystem and SFTP (S10)
## Overview
One optional module, `ssh-filesystem`, adds a Files page for browsing and managing files on a server over SFTP:
- directory browsing with file metadata;
- hidden files, a name filter over the current directory, and a bounded text preview;
- upload and download with progress and cancellation;
- new folder, rename, move and confirmed deletion;
- explicit read-only and read/write modes.

SFTP runs as a subsystem channel on the server's existing SSH connection. It reuses that connection's authentication and pinned host key and opens no new connection. Everything runs as the SSH user. There is no `sudo`, no shell command and no AI access.

| App            | Files page                 | Write actions                                |
| -------------- | -------------------------- | -------------------------------------------- |
| Deploy         | Yes                        | Yes (user switches to read/write per server) |
| Generated apps | Only with `--enable-files` | Only with `--enable-file-write` as well      |
| Doctor         | No                         | No                                           |

Out of scope: editing files in place, recursive delete, directory upload or download, recursive search, chmod and chown, drag and drop, symlink creation, root access, and SSH tunneling (future roadmap).
## What exists and is reused
- **Transport.** The `terminal` precedent (ADR-0008):
  - a cargo feature in `ossiframe-ssh` and `ossiframe-desktop`;
  - a channel opened on the existing `SshExecutor` handle;
  - a default-refusing method on the desktop `Connection` trait;
  - sessions closed on disconnect, server removal and host key change;
  - no per-server operation lock.
- **russh 0.65.4.** `Channel::request_subsystem` and `Channel::into_stream` exist in the version we use, checked in the local registry source.
- **Module contract.** The module registers zero operations, like `ssh-terminal`. The copilot's `ToolSet` therefore cannot reach it; a test asserts this.
- **Opt-in flags.** The generator pattern from `--enable-provisioning` and `--enable-terminal`: the module is refused without the flag, and the flag without the module. Drift tests compare command lists with `build.rs` and the capability file.
- **Backend dialogs.** The `logs_save` pattern: the backend opens the save or open dialog through `tauri-plugin-dialog`'s Rust API. The frontend never supplies a local path, and no window gets `dialog:` permissions. Deploy already has the plugin.
- **Operation awareness.** `Store::has_unresolved_operation`, as used by the terminal notice.
- **S09 components:** `PageHeader` tabs, `Toolbar`, `DataTable` (keyboard rows, `selectedKey`), `KeyValue`, `Code`, `Notice`, `Status`, `EmptyState`, `DisconnectedState`, `UnavailableState`, `ConfirmDialog`, `Dialog`, `Field`, `Input` and `icons`.
## Recommended smallest implementation
| Decision                  | Choice                                                                                                                                                                                                                                                                                                                                                                               | Why                                                                                                                                                            | Rejected                                                                                                       |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| SFTP protocol | `russh-sftp` 4.0.0 `RawSftpSession` over `channel.into_stream()` after `request_subsystem("sftp")`, with the `raw-string` feature. The high-level `SftpSession::read_dir` reads a whole directory before returning, so listings use the raw `opendir`/`readdir` loop, which stops at the bound. `raw-string` keeps a non-UTF-8 name from failing a whole listing | Steering forbids implementing SSH protocol code. The client is transport-agnostic (russh is only its dev-dependency, at 0.65), so there is no version coupling | Writing SFTP packets ourselves; `scp`/`cat` through exec (shell commands, no metadata); a local `sftp` process |
| Feature gating            | `ossiframe-ssh` feature `sftp = ["dep:russh-sftp"]`; `ossiframe-desktop` feature `files = ["ossiframe-ssh/sftp"]`; module `ossiframe-mod-ssh-filesystem` features `tauri` (read commands) and `write` (adds write commands)                                                                                                                                                          | Without the features, no SFTP code is compiled. Read-only apps do not even contain the write commands                                                          | A runtime flag only                                                                                            |
| Session                   | One SFTP session per connected server, opened on first use and reopened if its channel closed. Request timeout 30 s. Closed on disconnect, server removal and host key change, like terminals                                                                                                                                                                                        | Small and bounded                                                                                                                                              | A channel per request; a second SSH connection                                                                 |
| Modes | Two layers. Build: the app registers write commands only with the `write` feature, and `files_set_mode` refuses read/write in a build without it. Runtime: each server's file session starts read-only, the user switches it with `files_set_mode`, and it resets to read-only on every new connection (a different connection object counts as new). The backend refuses every write command in read-only mode | Read-only is the default and the backend enforces it, not the UI | A UI-only toggle |
| Read commands             | `files_info`, `files_list`, `files_stat`, `files_preview`, `files_download`, `files_transfers`, `files_cancel`, `files_set_mode`                                                                                                                                                                                                                                                     | Typed, intent-level                                                                                                                                            | A generic "sftp request" command                                                                               |
| Write commands | `files_pick_upload` (backend open dialog; returns a single-use token, the file name and size), `files_upload`, `files_mkdir`, `files_rename` (rename and move), `files_delete` | Same | — |
| Paths                     | `RemotePath`: absolute, at most 4,096 bytes, no NUL. New names (`mkdir`, rename target name, uploaded file name): one component, 1 to 255 bytes, not `.` or `..`, no `/`, NUL or control characters. Navigation resolves through SFTP `realpath`; displayed names escape control characters                                                                                          | Typed values at the IPC boundary                                                                                                                               | Lexical `..` handling (wrong with symlinks)                                                                    |
| Listing | `readdir` of one directory. Collection stops at 10,000 entries and sets a `truncated` flag; nothing beyond the bound is read or kept. Per entry: name, kind (file, directory, symlink, other), size, modified time, permission string and octal, uid and gid. Symlink targets load on selection (`readlink`). Names that are not UTF-8 or contain control characters are shown escaped and cannot be acted on, because their path cannot round-trip through IPC | Bounded; enough metadata | Recursive listing |
| Hidden files and search   | Hidden (`.`-prefixed) entries are hidden by default, with a toggle. Search filters the loaded listing by name, client side                                                                                                                                                                                                                                                           | No extra remote work                                                                                                                                           | Remote `find` (a shell command)                                                                                |
| Preview | The first 256 KiB of a regular file, read in chunks that stop at the bound. Directories, FIFOs, sockets, devices and symlinks to them are refused (reading a FIFO could block). NUL in the first 8 KiB or invalid UTF-8 shows "Binary file, download it instead". A larger file shows "First 256 KiB of N". Plain text in `Code`, no highlighting | Bounded; no HTML from the server | Editing; syntax highlighting (dependency) |
| Download | Regular files only; special files are refused. The backend save dialog picks the local file. Data streams in 32 KiB reads, up to the size seen at start, into a uniquely named temporary file `.<name>.ossiframe-part-<random>` next to the target, created exclusively (`create_new`). On completion: if the target existed when the user confirmed replacing it in the save dialog, the temporary file is renamed over it; otherwise it is hard-linked to the target, which fails if a file appeared there meanwhile, and then removed. On cancel or failure the temporary file is deleted | No partial file looks complete; no unintended overwrite | Frontend-chosen paths; writing the target directly |
| Upload | Two steps. `files_pick_upload` opens the backend dialog and keeps the chosen local regular file under a single-use token (at most 8 pending, 10 minutes). `files_upload(dir, token, overwrite)` writes it to a uniquely named remote temporary file `.<name>.ossiframe-part-<random>` opened with `CREATE \| EXCLUDE \| WRITE` (O_EXCL), so it never truncates or follows an existing entry. Plain SFTP `rename`, which refuses an existing target, finalizes it. With `overwrite`, which the UI asks the user to confirm, `posix-rename` replaces the target; without server support the upload is refused before it starts. On cancel or failure the temporary file is removed; if that is impossible (connection lost), the result reports its path | Atomic and exclusive; honest about leftovers | Writing the target in place |
| Progress and cancellation | Each transfer gets an id and a Tauri `Channel` of progress events (bytes, total), at most 10 per second. `files_cancel` stops after the current chunk. States: running, completed, cancelled, failed, interrupted. At most 2 transfers per server and 4 in total, reserved under one mutex; beyond that the request is refused, not queued. History keeps the last 50 finished transfers and drops the oldest as new ones finish | Bounded; reuses the terminal's channel pattern | A transfer queue; resume |
| Delete | Files, symlinks (the link only) and empty directories. Non-empty directories are refused with "Directory is not empty"; recursive delete is deferred. Confirmation requires typing the entry's name, and the backend checks the typed name against the path (design-system rule) | Smallest safe scope | Recursive delete (unbounded remote work) |
| Rename and move           | One `files_rename(from, to)`: rename edits the name in place; move takes a destination directory and keeps the name. Plain SFTP rename, which fails if the target exists                                                                                                                                                                                                             | No silent overwrite                                                                                                                                            | —                                                                                                              |
| SSH access protection | The protected subtree is `~/.ssh` and everything in it, both as `<home>/.ssh` and as its `realpath` when that differs (a symlink). Paths are compared after resolving the parent with `realpath` and appending the final name; the final component is not followed, so acting on a symlink acts on the link. Sources (delete, rename, move) are refused if inside the subtree or an ancestor of it (`/`, `/home`, the home directory). Destinations (rename and move target, new folder, upload target and its temporary file) are refused if inside the subtree, using the resolved parent of the new path. Best-effort, not race-proof: the server can change between the check and the request. A custom `AuthorizedKeysFile` in `sshd_config` is not detected. Both limits are documented | Steering: never remove the last working SSH access path | No protection; reading `sshd_config` |
| Operation conflicts | Atomic and bidirectional, through one in-memory per-server `ServerActivity` registry in `ossiframe-desktop`, owned by `ServerService`. The provisioning engine's existing local claim set moves into it. Under one mutex, a managed operation claim fails while file writes are active on that server, and a file write fails while an operation claim is held. A file write then also refuses a persisted unresolved operation (pending, running, verifying, unknown outcome). A write request holds its guard for the whole request, and an upload for the whole transfer. Reads and downloads take no guard | Lock conflicting critical work without taking the per-server operation lock | Taking the per-server lock (blocks operations during long transfers); a check without a shared claim (racy) |
| Unknown results           | If the connection drops during a write request, the result is "Result unknown. Reconnect and refresh to check." No automatic retry                                                                                                                                                                                                                                                   | Steering: never retry an unknown outcome                                                                                                                       | Assuming failure                                                                                               |
| Errors                    | SFTP status codes map to typed errors: not found, permission denied ("not permitted for <user>"), already exists, not empty, unsupported, connection lost, timeout. Server messages are capped at 200 characters                                                                                                                                                                     | Clear and bounded                                                                                                                                              | Raw protocol errors                                                                                            |
| Privacy                   | File contents, previews and transfer data are never logged, stored or sent to the copilot. Paths appear only in the UI and in error results returned to it                                                                                                                                                                                                                           | Steering: no raw output in logs                                                                                                                                | —                                                                                                              |
| AI                        | Zero operations, no `AssistButton` on the Files page, no copilot context kind. `ToolSet` rejects the module (test)                                                                                                                                                                                                                                                                   | Requirement: no AI file access                                                                                                                                 | —                                                                                                              |
| Doctor                    | Does not depend on the module or feature `files`, and registers no `files_*` command. Drift tests check this                                                                                                                                                                                                                                                                         | Doctor stays unchanged and read-only                                                                                                                           | —                                                                                                              |
## Steering exception (approved with ADR-0009)
SFTP is generic file access over IPC and does not go through the Core executor, so it is a narrow exception to two rules in `.kiro/steering/engineering.md`:
- **Architecture:** "All remote commands go through the Core executor using a structured command ... The one exception is the opt-in `ssh-terminal` module (ADR-0008)". The rule gains a second exception: the opt-in `ssh-filesystem` module (ADR-0009). It is an SFTP subsystem channel inside `ossiframe-ssh` that sends typed SFTP requests, never shell commands. It is driven only by the user's actions on the Files page, never by modules, the operation engine, the AI copilot or Doctor.
- **Security:** "No generic shell or file access, except the opt-in `ssh-terminal` commands (ADR-0008), which Doctor never registers". This becomes: "except the opt-in `ssh-terminal` (ADR-0008) and `ssh-filesystem` (ADR-0009) commands, which Doctor never registers".

ADR-0009 records the boundaries:
- the file access runs as the SSH user, without `sudo`;
- write commands exist only in builds with the `write` feature and start disabled per server;
- writes and managed operations exclude each other;
- the `~/.ssh` protection is best-effort.
## Dependencies
- **Rust:**
  - `russh-sftp` 4.0.0: Apache-2.0, published 2026-11-21, about 2.6 million recent downloads, maintained.
  - It adds two crates not already in `Cargo.lock`: `dashmap` (MIT) and `serde_bytes` (MIT or Apache-2.0).
  - Its other dependencies are already in the tree: `bytes`, `bitflags` 2, `jiff` 1, `log`, `tokio-util`, `thiserror` 2.
  - Ossiframe installs no `log` subscriber, so the crate's logging writes nothing.
  - Run `cargo audit` when adding it.
- **npm:** none.
- **Tauri:** `tauri-plugin-dialog` (already in Deploy). Generated apps get it when they include `linux-logs` or `ssh-filesystem`.
## Components
- `crates/ossiframe-ssh/src/sftp.rs` (feature `sftp`): `SshExecutor::open_sftp()`. It returns an `SftpClient` wrapper whose methods take and return Ossiframe types, so no russh or russh-sftp type appears in the public API.
- `crates/ossiframe-desktop/src/files.rs` (feature `files`):
  - `Connection::open_sftp`, which refuses by default;
  - the `Files` manager: a session per server, the mode, transfers and their limits, the protection checks, the operation-conflict check, and closing sessions on disconnect, removal and host key change.
- `modules/ssh-filesystem`: the module (zero operations) and commands (feature `tauri`, with `write`). It exports `READ_COMMAND_NAMES` and `WRITE_COMMAND_NAMES`. Its UI in `ui/` provides the `Files` page.
- **Deploy:** registers the module with `write`, its commands, `build.rs` and capability entries, and drift tests.
- **Generator:** a catalog entry, plus `--enable-files` and `--enable-file-write`.
- **Doctor:** a drift test only.
- **Docs:** the security section, the module catalog, known limitations, and `docs/verification/s10-ssh-filesystem.md`.
## UI
- **Page:** "Files" in the Deploy sidebar (icon `Folder`), not `offline`. It shows `DisconnectedState` when the server is disconnected.
- **Header row:**
  - path breadcrumbs, with a typed path field to jump to a path;
  - Up and Refresh;
  - "Show hidden files" and a name search box;
  - a mode control, "Read-only" or "Read and write". Switching to read/write shows a `Notice`: "Changes apply directly as <user>. Ossiframe does not track or undo them."
- **Listing:** `DataTable` with Name, Size, Modified, Permissions and Owner (uid:gid). Enter opens a directory or selects a file.
- **Side panel:** the selected entry's metadata (`KeyValue`), the symlink target, the preview, and actions. Download is always available; Rename, Move and Delete appear in read/write mode.
- **Toolbar actions (read/write):** Upload and New folder.
- **Transfers:** a section listing running and finished transfers in this session, each with a progress bar, bytes and Cancel.
- **States:** a loading skeleton; an empty directory; permission denied (`UnavailableState` with the user name); truncated listings; and notices for an operation in progress and for unknown results.
## Verification
- **Unit tests** (high-risk logic only):
  - `RemotePath` and name validation with hostile input (NUL, control characters, `..`, `/` in names, length);
  - protected-path checks, including through a symlink resolution result;
  - the mode gate (write refused in read-only mode and after a reconnect);
  - the write refusal during an unresolved operation;
  - transfer limits, cancellation and cleanup of partial files (with a fake client);
  - the preview binary and size bounds;
  - SFTP error mapping without data;
  - `ToolSet` rejects `ssh-filesystem`;
  - Doctor drift (no `files_*`, no module, no `files` feature);
  - Deploy drift (command lists match `build.rs` and the capability file).
- **Live checks, by the user, on the Deploy server only (never the Doctor server):**
  - browsing and hidden files;
  - preview of text, large and binary files;
  - download and upload with progress and cancel;
  - an overwrite confirmation;
  - mkdir, rename, move and delete;
  - refusals for a non-empty directory, `~/.ssh/authorized_keys` and a root-owned path;
  - read-only mode refusals;
  - a disconnect during a transfer.
  - Results are recorded in `docs/verification/s10-ssh-filesystem.md`.
- **Generated app:** one generated with `--enable-files` only builds and registers no write command; one with `--enable-file-write` builds with them.
## Review decisions
- S10 and ADR-0009 are approved.
- Both generator flags stay (`--enable-files`, `--enable-file-write`).
- All proposed limits stay: 256 KiB preview, 10,000 entries, 2 transfers per server and 4 in total. Transfer history is capped at 50.
- Recursive delete is deferred.
- Safety details added at review:
  - the whole `~/.ssh` subtree is protected, for sources and resolved destinations, on a best-effort basis;
  - the operation guard is atomic and bidirectional;
  - temporary files are unique and created exclusively;
  - read-only builds refuse write mode;
  - bounds are enforced during collection;
  - special files are refused for preview and download.
