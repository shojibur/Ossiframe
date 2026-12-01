# Known limitations
This is the single list of what Ossiframe does not do and what has not been checked on a real server. Items leave this page only when they are fixed or verified, with a record in [verification/](verification/).
Status words used across the docs: **Implemented**, **Verified live**, **Partly verified**, **Not verified**. Only **Verified live** and **Partly verified** link to a record.
## Open live checks
v0.1.0 was published before these ran on a real server. They are the checks to run first for the next release, and each line links the evidence so far.
- **Host keys and credentials.** A changed host key blocks the connection and the replacement flow works. A passphrase-protected key works (prompt, wrong passphrase, saved passphrase). Evidence so far: [s01](verification/s01-skeleton-foundation.md).
- **Provisioning recovery.** A verify-only re-run on an already provisioned server. An UnknownOutcome after an SSH disconnect, then Reconcile. Evidence so far: [s04](verification/s04-infrastructure-provisioning.md).
- **Application deployment.** A Laravel app with a database. A private repository with a deploy key. Redeploy. Rollback. Removal. Evidence so far: [s05](verification/s05-application-deployment.md).
- **Release build.** The Gatekeeper prompts and keychain prompts on a downloaded build, on a clean macOS user. The maintainer installed and opened the v0.1.0 build on their own account and saw the "Apple could not verify" prompt ([s14](verification/s14-release-readiness.md)). A clean-user run and the keychain prompts are not recorded.
- **Monitoring, Logs and Terminal.** Doctor's Monitoring and journal Logs ran on a real server on 2026-11-30 ([s14](verification/s14-release-readiness.md)). In Deploy, a Terminal session opened and ran commands the same day. Resize, paste and full screen did not run.
- **Files.** Browse, transfer and (in read and write mode) change files on a real server. Evidence so far: read-only browsing of `/var` ran on 2026-11-30 ([s14](verification/s14-release-readiness.md)); transfers and write mode have not run.
- **Tunnels.** Start a tunnel and use it from a local client on a real server. Evidence so far: a tunnel to a server port was started and was listening on 2026-11-30 ([s14](verification/s14-release-readiness.md)); no client has connected through it.
- **Terminal in the release build.** The first release build showed terminal text without a monospace font or colours, because the content security policy blocked the styles xterm adds at run time ([s14](verification/s14-release-readiness.md)). Apps that enable the terminal now allow inline `<style>` elements, and nothing else is relaxed. The fix was checked in the macOS web engine with the release policy, and has not yet been confirmed in the published build against a server.
## Also not verified
These shipped in v0.1.0 as implemented but not verified.
- **AI assistant.** No request has been made to a provider with a real key from Doctor or Deploy. Not checked: Analyze with AI, Explain finding and chat in Doctor; Diagnose failure and Ask about this app in Deploy; the consent dialog, redaction of what is sent, Cancel, the wrong-key error, and that opening pages sends nothing.
- **Password authentication.** Implemented, never tested. Password login is disabled on the only test server.
- Every "Not verified on a real server" and "Not supported" item below.
## Platforms and distribution
- Desktop builds exist for macOS on Apple Silicon only. Intel macOS, Linux and Windows are not built or tested ([ADR-0007](decisions/0007-project-generation-and-distribution.md)).
- Windows x64 is experimental. A separate CI check builds Doctor and Deploy for Windows x64 and runs the `ossiframe-cli` tests ([latest run](https://github.com/shojibur/Ossiframe/actions/runs/46360723212) on `bbf47d4`: both `.exe` builds and the generator tests passed; an earlier run failed the generator tests before the Windows path fixes). The apps have never been run on Windows. Known gaps: the OS keychain has a macOS backend only, so saving passwords, passphrases and API keys fails on Windows; a `~/` key path is expanded with `HOME`, which Windows does not normally set, so the server form's key picker (it also tries `USERPROFILE`) can offer a path that the connection then cannot expand; and, from an earlier code review that was not repeated, the generator's managed-file hashes may use `\` separators on Windows, so a project moved between Windows and macOS could look changed.
- Release builds are ad-hoc signed unless the maintainer built them with Apple signing secrets. Ad-hoc builds are not notarized, so macOS asks for confirmation on first launch. See [install.md](install.md).
- There is no auto-updater. Updates are a manual download.
- Servers: Ubuntu 24.04 only. Ubuntu 26.04 is not verified ([compatibility.md](compatibility.md)).
- v0.1.0 was published on 2026-12-01. It has macOS Apple Silicon builds only, and no Windows or Linux files. Its files were built by CI from commit `eeaf661`; the tag points at `2af22d1`, which differs only in `CHANGELOG.md` and `docs/release-notes.md`.
## Not verified on a real server
### SSH and credentials
Record: [s01](verification/s01-skeleton-foundation.md) (**Partly verified**).
- Encrypted private keys, changed host key and its replacement (open checks above).
- Password authentication (above).
- Reconnect after an app restart with a saved secret.
- Detecting a network drop through keepalive.
- Errors for an unreachable host or a wrong port.
- Editing host or port deleting the saved secret.
- Keychain behaviour with an ad-hoc signed build.
- Idle memory of the running app.
### Doctor
Record: [s03](verification/s03-ossiframe-doctor.md) (**Verified live** on one Ubuntu 24.04 server, with notes).
- A visible `unavailable` outcome in the UI was never observed live; unit tests cover it.
- Certificate discovery, positive matching of `php*-fpm` packages, and server-side logs were not examined.
### Provisioning
Record: [s04](verification/s04-infrastructure-provisioning.md) (**Partly verified**). One full install succeeded on a fresh Ubuntu 24.04 server with every component verified. Not run yet:
- the fix for the "package list is incomplete" preflight blocker;
- a verify-only re-run on an already provisioned server (open check);
- rejection after a server change, after plan expiry, and after a changed digest;
- a second plan or desktop seeing the server lock as busy;
- edits and profile removal refused during an operation;
- an SSH disconnect during `apt-get install`, then Reconcile and "Mark resolved" (open check);
- the `DPkg::Lock::Timeout` wait while unattended-upgrades holds the dpkg lock;
- Doctor against a provisioned server.
The dpkg health check reads package states without root. It does not cover the missing-metadata checks of `dpkg --audit`.
### Application deployment
Record: [s05](verification/s05-application-deployment.md) (**Partly verified**). One static app was created and deployed on a real server with both health checks passing. Not verified:
- opening a deployed site from a browser;
- PHP and Laravel app creation and deployment, and the database (open check);
- private repositories with a deploy key, and pinned Git host keys (open check);
- the boot check, the release switch, rollback and removal (open check);
- the HTTP health check and its `X-Ossiframe-App` header;
- that `install` from `/dev/stdin`, setgid directory modes and `open_basedir` behave as designed on Ubuntu 24.04.
### AI assistant
**Not verified.** See "Also not verified" above.
### Monitoring, Logs and Terminal
**Implemented.** Doctor's Monitoring and journal Logs are **Partly verified** (2026-11-30, [s14](verification/s14-release-readiness.md)); the Terminal is **Not verified**. Not checked:
- Monitoring: the process list, rates after a gap, and the interval and pause behaviour.
- Logs: file log sources, live tail, rotation, filters, copy and export through the save dialog.
- Terminal (Deploy): opening a session and typing ran on 2026-11-30. The release build showed no monospace font or colours; see the open checks above. Not checked: resize, full screen, paste confirmation, and closing on disconnect and host key change.
- `journalctl --since` and cursor behaviour, and behaviour across journal rotation.
- That Doctor shows Monitoring and Logs and has no terminal.
### Files
**Implemented.** Read-only browsing is **Partly verified** (2026-11-30, [s14](verification/s14-release-readiness.md)). Not checked:
- Hidden files, previews of text, large and binary files.
- Upload and download with progress and cancel, overwrite confirmation, and a disconnect during a transfer.
- New folder, rename, move and delete, and the refusals for a non-empty folder, `~/.ssh` and a root-owned path.
- Read-only mode refusals and the reset to read-only after reconnecting.
- Behaviour with OpenSSH's `sftp-server` on Ubuntu 24.04, including `posix-rename` support.
### Tunnels
**Implemented.** Starting a tunnel is **Partly verified**: one was listening on a local port on 2026-11-30 ([s14](verification/s14-release-readiness.md)). Not checked:
- A MySQL client and an HTTP request through a tunnel, with live counters.
- A port conflict with another local program, and stop with open connections.
- Concurrent start and stop, disconnect cleanup, and a refused forward (`AllowTcpForwarding no`).
- That the listener is not reachable from another machine.
### Generator and standalone apps
Records: [s02](verification/s02-modules-and-generator.md) (**Partly verified**). Git-pinned standalone checks of the audit and deployment modules passed; their records are being added under `docs/verification/`.
## Not supported yet
### Provisioning
- Base stack only: NGINX, PHP 8.3 with PHP-FPM, Composer, MySQL, Git, and optional Redis and Certbot, from the Ubuntu archive. No PostgreSQL, no other PHP versions, no third-party package sources.
- Updates and upgrades of installed packages are shown as information only. There is no upgrade action.
- No firewall changes.
- Passwordless sudo is required. There is no sudo password path.
- The generated provisioning navigation is flat. Deploy groups the five provisioning pages under one Provisioning entry in its own composition, and the generator does not produce that grouping.
### Application deployment
- App types: Laravel, generic PHP and static HTML. WordPress, Node.js, Python and Docker are not supported.
- HTTPS: an application is served over HTTP until you choose **Enable HTTPS** on its Settings tab. It is implemented and has not run on a real server ([record](verification/s18-https-certificates.md)). It needs a domain that points to the server, ports 80 and 443 open in the hosting provider's console, and the HTTP-01 challenge. No wildcard certificates, no other certificate authority, and no certificates for sites Ossiframe did not create. Shared names such as sslip.io may be refused or rate limited by Let's Encrypt.
- The "Use a test address" button fills in `<slug>.<server-ip>.sslip.io`, which depends on the free third-party sslip.io DNS service. It appears only when the server's host is a public IPv4 address. Anyone who knows the address can open the site.
- No queue workers, no scheduler, no user-defined deploy steps, no database password rotation.
- PHP-FPM `pm.max_children` is fixed at 5 per app.
- Private repositories need SSH with a deploy key. Private HTTPS repositories are not supported.
- The Repository tab can change the branch, or the URL within the same access type, host and port. Switching between HTTPS and SSH or to another Git host needs a new application.
- Deployments are manual and approved each time. Deploy on push, webhooks, GitHub sign-in and repository browsing are not available.
- One operation at a time per server. Two apps on one server cannot deploy at the same time.
- Rollback switches code only. It does not undo database migrations.
- A failed health check after the switch leaves the new release live. Roll back yourself.
- A Laravel app with no route at `/` fails the HTTP check, which requires a 2xx or 3xx response.
- A plan that carries secrets (the database password or `.env` changes) is held in memory only. If the app restarts before you approve, create the plan again.
- A failed create keeps its slug reserved. Remove the app and create it again under a different slug.
- The Operation tab notice for an unknown outcome names the tab but is not a clickable link.
### AI assistant
- Log masking is best effort. A secret in a log line can be missed, so log tools need a separate consent that is off by default.
- Laravel application logs are not available to the assistant. Only service logs and the NGINX error log are.
- Local models and providers other than Anthropic, OpenAI and Amazon Bedrock are not supported. Bedrock uses a Bedrock API key only: no IAM access keys, no SigV4, no AWS profiles, no China regions. No request has been sent to Bedrock with a real key, and the default model id is an example from the AWS documentation that is not verified for any account. Tool use depends on the model: choose one that supports it.
- The API key is stored per provider and per app. Doctor and Deploy do not share one.
- Conversations are kept in memory only and are cleared on disconnect, Clear and exit.
### Monitoring, Logs and Terminal
- Log sources can be unreadable without the `adm` group (files) or `adm` or `systemd-journal` (journal). Ossiframe does not use `sudo` for logs and shows a hint instead.
- Process CPU in Monitoring is approximate (derived between two samples).
- Terminal: no session recording.
- Metrics history and log text are in memory only and are lost on disconnect or restart.
### Files
- No recursive delete. Only files, symlinks and empty folders can be deleted.
- No in-place editing, directory upload or download, recursive search, chmod or chown, drag and drop, or resume of interrupted transfers.
- The `~/.ssh` protection is best-effort and not race-proof, and a custom `AuthorizedKeysFile` location in `sshd_config` is not detected.
- Entries whose names are not UTF-8 or contain control characters are shown escaped and cannot be acted on.
- An interrupted upload can leave a hidden `.<name>.ossiframe-part-<random>` file on the server. The transfer result shows its path.
- The operation exclusion covers one app instance. Another Ossiframe installation is stopped by the remote operation lock only when it starts a managed operation.
### Tunnels
- Local TCP forwarding only: no reverse forwarding, SOCKS, UDP or Unix sockets.
- Listeners use IPv4 loopback (`127.0.0.1`) only. Remote IPv6 destinations work.
- No automatic start or reconnection, and no idle timeout. A tunnel stops when its server disconnects or the app exits.
- "Suggest free port" is advisory. Another program can take the port before the tunnel starts.
- Any program on this computer can use a running tunnel's port. Forwarding is not read-only.
- A stopped tunnel shows its last destination result labelled "Last run". It says nothing about current reachability.
### Generator
- The generator runs only from a checkout of this repository. No standalone binary is distributed (deferred until after `v0.1.0`).
- `add`, `remove` and `new-module` need `ossiframe.json`. Projects generated before it existed are refused.
- They also need the checkout at the project's pinned commit with no uncommitted changes. Changing the pin is not supported.
- Conflicts are resolved by a hand merge and `--accept-merged`. There is no three-way merge, and changed copied module folders must be restored first.
- The security-declaration check compares fixed declaration lines. It does not parse Rust, and the generated app's own drift tests remain the final check.
- A generated app gets `app-deploy` only with `--enable-app-deploy` together with `--enable-provisioning`. Presets never enable it.
### Not implemented
- A CLI application that manages servers, separate NGINX, PHP, MySQL and Laravel modules, user-editable deploy scripts, and streamed command output to the frontend.
