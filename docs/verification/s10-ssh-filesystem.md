# S10 SSH Filesystem: verification

Status: **Not verified** live. Files is a release blocker for v0.1.0 (`docs/known-limitations.md`).

## What was checked

- Unit tests at revision `ff0b949`:
  - `ossiframe-desktop` files manager: 21. They cover hostile paths and names, the protected `~/.ssh` subtree (including resolved parents), the read-only mode gate and its reset on reconnect, writes refused during an operation, transfer slot limits, no partial file after a cancelled download, uploads through an exclusive temporary file, preview and listing bounds, and delete and rename rules.
  - `ossiframe-ssh` SFTP transport: 2 (error mapping, file kinds).
- Drift tests: Doctor has no `files_*` command, module or `files` feature. Deploy registers exactly the read and write commands. The copilot tool set rejects the module.
- Full local test run at the end of S10: 747 passed, 0 failed.
- CI: [CI #18](https://github.com/shojibur/Ossiframe/actions/runs/46235695137) on `70e6225` passed.

## Not recorded

- Browsing and hidden files; preview of text, large and binary files.
- Download and upload with progress and cancel; the overwrite confirmation.
- mkdir, rename, move and delete.
- Refusals for a non-empty directory, `~/.ssh/authorized_keys`, a root-owned path and read-only mode.
- A disconnect during a transfer.
- A generated app run with `--enable-files` and with `--enable-file-write`. The generator tests cover the generated command lists.
