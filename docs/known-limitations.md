# Known limitations

What Ossiframe does not do yet, and what has not been checked on a real server. Each item names its source. Items are removed only when they are fixed or verified, with the evidence recorded in `docs/verification/`.

## Platforms

- Desktop builds exist for macOS on Apple Silicon only. Intel macOS, Linux and Windows are not built or tested. (ADR-0007, S06 design)
- Release builds are ad-hoc signed and not notarized, so macOS asks for confirmation on first launch. (S06 design)
- There is no auto-updater. Updates are a manual download. (S06 design)
- Servers: Ubuntu 24.04 only. Ubuntu 26.04 is not verified. (`docs/compatibility.md`)

## Not verified on a real server

### SSH and credentials (S01)

Source: `docs/verification/s01-skeleton-foundation.md`.

- Encrypted private keys: passphrase prompt, wrong passphrase, saved passphrase.
- Password authentication. It is implemented but has never been tested; password login is disabled on the test server.
- Reconnect after an app restart with a saved secret.
- Detecting a network drop through keepalive.
- A changed host key blocking the connection, and the replacement flow.
- Errors for an unreachable host or a wrong port.
- Editing host or port deleting the saved secret.
- Keychain behavior with an unsigned or ad-hoc signed build.
- Idle memory of the running app.

### Doctor (S03)

Source: `docs/verification/s03-ossiframe-doctor.md`.

- A visible `unavailable` outcome in the UI was never observed live; it is covered by unit tests only.
- Certificate discovery, positive matching of `php*-fpm` packages, and server-side logs were not examined.

### Provisioning (S04)

Source: `docs/verification/s04-infrastructure-provisioning.md`.

- One full install succeeded on a fresh Ubuntu 24.04 server with every component verified, and a later preflight confirmed that a provisioned server no longer blocks itself on its own listeners (`d937118`). Not run yet:
  - the fix for the "package list is incomplete" preflight blocker;
  - a verify-only re-run on an already provisioned server;
  - rejection after a server change, after plan expiry, and after a changed digest;
  - a second plan or desktop seeing the server lock as busy;
  - edits and profile removal refused during an operation;
  - an SSH disconnect during `apt-get install`, then Reconcile and "Mark resolved";
  - the `DPkg::Lock::Timeout` wait while unattended-upgrades holds the dpkg lock;
  - Doctor against a provisioned server.
- The dpkg health check reads package states without root. It does not cover the missing-metadata checks of `dpkg --audit`.

### AI copilot (S07)
Source: `.kiro/specs/07-ai-assistant/`. Implemented, but no request has been made to a provider from Doctor or Deploy with a real key, and no result is recorded in `docs/verification/`. Not checked:
- Doctor: Analyze with AI, Explain finding and chat.
- Deploy: Diagnose failure and Ask about this app.
- The consent dialog, redaction of what is sent, Cancel, the wrong-key error, and that opening pages sends nothing.
### Shared infrastructure tools (S08)
Source: `.kiro/specs/08-shared-infrastructure-tools/`. Implemented, but nothing has been run against a real server and no result is recorded in `docs/verification/`. Not checked:
- Monitoring: sample and process parsing on real Ubuntu servers, rates, and the interval and pause behaviour.
- Logs: journal and file tailing, rotation, filters, copy and export through the save dialog.
- Terminal in Deploy: open, typing, resize, full screen, paste confirmation, and closing on disconnect and host key change.
- `journalctl --since` and cursor behaviour is unverified, and so is behaviour across journal rotation.
- That Doctor shows Monitoring and Logs and has no terminal.

### SSH filesystem (S10)
Source: `.kiro/specs/10-ssh-filesystem/`. Implemented, but nothing has been run against a real server and no result is recorded in `docs/verification/`. Not checked:
- Browsing, hidden files, previews of text, large and binary files.
- Upload and download with progress and cancel, overwrite confirmation, and a disconnect during a transfer.
- New folder, rename, move and delete, and the refusals for a non-empty folder, `~/.ssh` and a root-owned path.
- Read-only mode refusals and the reset to read-only after reconnecting.
- Behaviour with OpenSSH's `sftp-server` on Ubuntu 24.04, including `posix-rename` support.
### SSH tunnels (S11)
Source: `.kiro/specs/11-ssh-tunnel/`. Implemented, but nothing has been run against a real server and no result is recorded in `docs/verification/`. Not checked:
- A MySQL client and an HTTP request through a tunnel, with live counters.
- A port conflict with another local program, and stop with open connections.
- Concurrent start and stop, disconnect cleanup, and a refused forward (`AllowTcpForwarding no`).
- That the listener is not reachable from another machine.
### Application deployment (S05)

Source: `docs/verification/s05-application-deployment.md`. One static app was created and deployed on a real server with both health checks passing. Not verified yet:

- Opening a deployed site from a browser.
- PHP and Laravel app creation and deployment, and the database.
- Private repositories with a deploy key, and pinned Git host keys.
- The boot check, the release switch, rollback and removal.
- The HTTP health check and its `X-Ossiframe-App` header.
- That `install` from `/dev/stdin`, setgid directory modes and `open_basedir` behave as designed on Ubuntu 24.04.

## Not supported yet

### Provisioning (S04)

- Base stack only: NGINX, PHP 8.3 with PHP-FPM, Composer, MySQL, Git and optional Redis, from the Ubuntu archive. No PostgreSQL, no other PHP versions, no third-party package sources. (S04 requirements)
- Updates and upgrades of installed packages are shown as information only; there is no upgrade action. (S04 design)
- No firewall changes. (S04 approval dialog)
- Passwordless sudo is required. (S04 requirements)

### AI copilot (S07)
- Log masking is best effort. A secret in a log line can be missed, so log tools need a separate consent that is off by default.
- Laravel application logs are not available to the copilot. Only service logs and the NGINX error log are.
- Local models and providers other than Anthropic and OpenAI are not supported.
- The API key is stored per provider and per app. Doctor and Deploy do not share one.
- Conversations are kept in memory only and are cleared on disconnect, Clear and exit.
### Shared infrastructure tools (S08)
- Log sources can be unreadable without the `adm` group (files) or `adm` or `systemd-journal` (journal). Ossiframe does not use `sudo` for logs and shows a hint instead.
- Process CPU in Monitoring is approximate (derived between two samples).
- Terminal: no session recording. File browsing is the separate `ssh-filesystem` module (S10).
- Metrics history and log text are in memory only and are lost on disconnect or restart.

### SSH filesystem (S10)
- No recursive delete: only files, symlinks and empty folders can be deleted.
- No in-place editing, directory upload or download, recursive search, chmod or chown, drag and drop, or resume of interrupted transfers.
- The `~/.ssh` protection is best-effort and not race-proof, and a custom `AuthorizedKeysFile` location in `sshd_config` is not detected.
- Entries whose names are not UTF-8 or contain control characters are shown escaped and cannot be acted on.
- An interrupted upload can leave a hidden `.<name>.ossiframe-part-<random>` file on the server. The transfer result shows its path.
- The operation exclusion covers one app instance. Another Ossiframe installation is stopped by the remote operation lock only when it starts a managed operation.
### SSH tunnels (S11)
- Local TCP forwarding only: no reverse forwarding, SOCKS, UDP or Unix sockets.
- Listeners use IPv4 loopback (`127.0.0.1`) only; remote IPv6 destinations work.
- No automatic start or reconnection, and no idle timeout. A tunnel stops when its server disconnects or the app exits.
- "Suggest free port" is advisory; another program can take the port before the tunnel starts.
- Any program on this computer can use a running tunnel's port. Forwarding is not read-only.
- A stopped tunnel shows its last destination result labelled "Last run"; it says nothing about current reachability.
### Application deployment (S05)

Source: S05 `tasks.md` notes and `design.md`.

- App types: Laravel, generic PHP and static HTML. WordPress, Node.js, Python and Docker are not supported.
- No TLS or Let's Encrypt; sites are served over HTTP only.
- The "Use a test address" button fills in `<slug>.<server-ip>.sslip.io`, which depends on the free third-party sslip.io DNS service. It appears only when the server's host is a public IPv4 address. Anyone who knows the address can open the site.
- No queue workers and no scheduler.
- No user-defined deploy steps.
- No database password rotation.
- PHP-FPM `pm.max_children` is fixed at 5 per app.
- Private repositories need SSH with a deploy key. Private HTTPS repositories are not supported.
- The Repository tab can change the branch, or the URL within the same access type, host and port. Switching between HTTPS and SSH or to another Git host needs a new application.
- Deployments are manual and approved each time. Deploy on push, webhooks, GitHub account sign-in and repository browsing are not available yet.
- One operation at a time per server. Two apps on one server cannot deploy at the same time.
- Rollback switches code only. It does not undo database migrations.
- A failed health check after the switch leaves the new release live; you roll back yourself.
- A Laravel app with no route at `/` fails the HTTP check, because the check requires a 2xx or 3xx response.
- A plan that carries secrets (the database password or `.env` changes) is held in memory only. If the app restarts before you approve, create the plan again.
- A failed create keeps its slug reserved. Remove the app and create it again under a different slug.
- The Operation tab notice for an unknown outcome names the tab but is not a clickable link.

### Generator
- A generated app's sidebar lists module pages in module order. Deploy's grouping of the provisioning pages under one Provisioning entry is Deploy's own composition and is not generated.
- The generator runs only from a checkout of this repository; no standalone binary is distributed (deferred until after `v0.1.0`).
- `add`, `remove` and `new-module` need `ossiframe.json`. Projects generated earlier are refused.
- They also need the checkout at the project's pinned commit with no uncommitted changes. Changing the pin is not supported.
- Conflicts are resolved by a hand merge and `--accept-merged`. There is no three-way merge, and changed copied module folders must be restored first.
- The security-declaration check compares fixed declaration lines. It does not parse Rust, and the generated app's own drift tests remain the final check.

- The `app-deploy` module is not offered by the project generator. Its Tauri commands live in the Deploy app, so a generated app cannot use it. (S06 design)
