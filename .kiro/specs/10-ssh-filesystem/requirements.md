# Requirements Document
## Introduction
S10 adds one optional module, `ssh-filesystem`: a Files page that browses and manages files on a server over SFTP, on the server's existing SSH connection. It is available in Deploy and, by explicit opt-in, in generated apps. Doctor is unchanged. These requirements are derived from `design.md`.
## Glossary
- **File_Session**: one SFTP subsystem channel on a server's existing SSH connection.
- **Mode**: a File_Session is either read-only or read/write.
- **Write action**: upload, new folder, rename, move or delete.
- **Protected subtree**: `~/.ssh` and everything in it, as `<home>/.ssh` and as its resolved path.
- **Special file**: anything that is not a regular file, directory or symlink (FIFO, socket, device).
- **Transfer**: one upload or download of a single file.
## Requirements
### Requirement 1: Transport
1. THE File_Session SHALL use an SFTP subsystem channel on the server's existing SSH connection, reusing its authentication and pinned host key, and SHALL NOT open a new SSH connection.
2. SFTP code SHALL be compiled only with the `sftp` feature of `ossiframe-ssh` and the `files` feature of `ossiframe-desktop`. No russh or russh-sftp type SHALL appear in a public API.
3. THE File_Session SHALL close on disconnect, server removal and host key change. Running transfers SHALL then end as interrupted.
4. File_Sessions SHALL NOT take the per-server operation lock.
### Requirement 2: Browsing
1. THE Files page SHALL start in the SSH user's home directory and SHALL list one directory at a time. Collection SHALL stop at 10,000 entries, and the page SHALL show that the listing was truncated.
2. Each entry SHALL show name, kind (file, directory, symlink, other), size, modified time, permissions and owner (uid:gid). A symlink's target SHALL be shown when the entry is selected.
3. THE user SHALL be able to open directories, go up, use breadcrumbs, enter a path and refresh.
4. Hidden entries SHALL be hidden by default and shown by a toggle. A search box SHALL filter the loaded entries by name, without remote commands.
5. Remote names SHALL render as text, with control characters escaped. Entries whose names are not UTF-8 or contain control characters SHALL NOT be acted on.
### Requirement 3: Preview
1. Selecting a regular file SHALL offer a text preview of at most its first 256 KiB, read no further than that bound and labelled when truncated. Special files SHALL be refused.
2. A file with a NUL byte in its first 8 KiB, or that is not valid UTF-8, SHALL show "Binary file" instead of a preview.
3. Previews SHALL be plain text and SHALL NOT be editable.
### Requirement 4: Transfers
1. Download SHALL accept regular files only. It SHALL write to a local file chosen in a save dialog opened by the backend, through a uniquely named, exclusively created temporary file. The temporary file SHALL replace the target only if the user confirmed replacing it in that dialog; otherwise finalizing SHALL fail if a file appeared at the target. The temporary file SHALL be deleted on cancel or failure.
2. Upload SHALL read one local regular file chosen in an open dialog opened by the backend. It SHALL write it to a uniquely named remote temporary file created exclusively (O_EXCL), and SHALL finalize with a rename that refuses an existing target. Replacing an existing file SHALL need explicit confirmation and an atomic replace supported by the server.
3. The frontend SHALL NOT supply local paths.
4. Each Transfer SHALL report progress (bytes and total) and SHALL be cancellable. It SHALL end as completed, cancelled, failed or interrupted. An interrupted upload SHALL report the path of any partial remote file.
5. At most 2 Transfers per server and 4 in total SHALL run at once, reserved atomically. Further requests SHALL be refused. At most 50 finished Transfers SHALL be kept.
### Requirement 5: Write actions
1. THE user SHALL be able to create a directory, rename an entry, move an entry to another directory and delete a file, symlink or empty directory.
2. Deleting a non-empty directory SHALL be refused.
3. Delete SHALL require typing the entry's name. Rename and move SHALL NOT overwrite an existing entry.
4. A Write action SHALL be refused when its source is inside the Protected subtree or an ancestor of it, or when its destination, resolved through its parent, is inside the Protected subtree. This protection SHALL be documented as best-effort and not race-proof.
5. File writes and managed operations SHALL exclude each other atomically: a managed operation SHALL NOT start on a server while a Write action or upload is active there, and a Write action or upload SHALL NOT start while an operation is claimed or unresolved there. Reads and downloads SHALL continue.
6. A Write action whose connection drops before a reply SHALL be reported as "Result unknown" and SHALL NOT be retried automatically.
### Requirement 6: Modes
1. Write commands SHALL exist only in apps built with the module's `write` feature. Builds without it SHALL refuse switching to read/write mode.
2. Every File_Session SHALL start read-only, SHALL be switched to read/write only by the user, and SHALL return to read-only on every new connection.
3. THE backend SHALL refuse every Write action in read-only mode.
4. THE page SHALL show the current Mode and, in read/write, that changes apply directly as the SSH user and are not tracked or undone.
### Requirement 7: Boundaries
1. All file access SHALL run as the SSH user, without `sudo` and without shell commands. ADR-0009 and the steering SHALL document this as a narrow exception to both the Core-executor rule and the no-generic-file-access rule.
2. Remote paths SHALL be validated as absolute, at most 4,096 bytes and without NUL. New names SHALL be one component of 1 to 255 bytes, not `.` or `..`, without `/`, NUL or control characters.
3. File contents, previews and transfer data SHALL NOT be logged, stored or sent to the copilot.
4. THE module SHALL register zero operations. THE copilot's tool allowlist SHALL reject it, and the Files page SHALL have no AI action.
5. Doctor SHALL NOT depend on `ssh-filesystem` or the `files` feature, and SHALL register no `files_*` command.
### Requirement 8: Apps and generator
1. Deploy SHALL include the module with the `write` feature.
2. THE generator SHALL include `ssh-filesystem` only with `--enable-files`, and its write commands only with `--enable-file-write` as well. Each flag SHALL be refused without its prerequisite.
3. Generated apps with and without write SHALL build in standalone mode.
4. THE only new Rust dependency SHALL be `russh-sftp`. No new npm dependency SHALL be added.
5. THE Files page SHALL use the S09 shared components.
### Requirement 9: Verification
1. Unit tests SHALL cover path and name validation, protected paths, the mode gate, the operation conflict, transfer limits and cleanup, preview bounds, error mapping, the `ToolSet` rejection and the Doctor and Deploy drift checks.
2. Live checks by the user on the Deploy server SHALL be recorded in `docs/verification/s10-ssh-filesystem.md`. The Doctor server SHALL NOT be used.
