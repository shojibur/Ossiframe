# Security
Ossiframe apps hold credentials that are often root-equivalent. This page is the threat model and the list of guarantees. Each statement describes the design and the code. Only items with a linked **Verified live** or **Partly verified** record were observed on a real server; the rest is implemented but not verified ([known-limitations.md](known-limitations.md)).
Report a vulnerability as described in the root [SECURITY.md](../SECURITY.md). Do not open a public issue for it.
## Trust boundaries
| Boundary                      | Rule                                                                                                                                                                                                                    |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| WebView → Rust backend        | Typed, intent-level IPC only. Backend validates every field. No command returns a secret. No generic shell or file IPC, except the opt-in terminal and Files commands below. Minimal Tauri capabilities and strict CSP. Apps that enable the terminal also allow inline `<style>` elements (`style-src-elem 'self' 'unsafe-inline'`), because the terminal view adds styles at run time; scripts stay `'self'` only, and Doctor keeps the strict policy. |
| Rust → keychain               | Only `ossiframe-desktop`'s vault code reads or writes secrets.                                                                                                                                                          |
| Rust → SQLite                 | No secrets stored.                                                                                                                                                                                                      |
| Rust → AI provider (optional) | HTTPS to a fixed host, user-triggered, after consent, with redacted data. See [AI assistant data flow](#ai-assistant-data-flow-optional).                                                                                   |
| Desktop → server              | SSH with a pinned host key. Remote output is untrusted input, rendered as text.                                                                                                                                         |
| SSH user → app users          | Application code (deploy scripts, Composer, Artisan) runs as a per-app Linux user, never as root.                                                                                                                       |
| Server → internet             | Packages from the Ubuntu archive only. Application code from the Git repository the user names.                                                                                                                         |
## Doctor guarantees
This section is the single owner of what Ossiframe Doctor cannot do. Other documents link here.
Doctor has no:
- terminal (`terminal_*` commands, `ssh-terminal` module, `terminal` features);
- file access (`files_*` commands, `ssh-filesystem` module, `sftp` and `files` features);
- port forwarding (`tunnel_*` commands, `ssh-tunnel` module, `forward` and `tunnels` features);
- provisioning or deployment (`provision_*` and `app_*` commands, `ubuntu-provisioning` and `app-deploy` modules);
- privileged execution. Its modules get a `ReadOnly` executor that refuses every privilege except `Privilege::User`, so `Root` and `RunAs` fail with `PrivilegeDenied` before anything is sent.
How this is checked:
- Doctor's `build.rs` command manifest and capability file list only its own typed commands. Drift tests in the Doctor crate assert that no command above appears.
- The CI step "Doctor dependency boundary" (`tools/check-doctor-boundary.sh`) fails the build if `cargo tree` shows one of these modules, crates or features in Doctor's dependency tree.
- Read-only behaviour comes from exposing only typed operations with predefined commands. A module manifest is not a sandbox.
What Doctor does include: `linux-inventory`, `linux-audit`, `linux-monitoring`, `linux-logs` and the optional `ai-assistant`. The assistant can run only read-only inventory and audit operations through the `ReadOnly` executor.
Limits: modules are trusted compiled Rust. Trusted code can build its own executor, so the guarantee holds for the code in this repository and for a Doctor build that adds no other module. A generated app that adds modules gets only what it enables.
## Credentials
- Passwords and key passphrases are prompted when connecting. Saving one to the OS keychain is optional and happens only after a successful login.
- Private keys are referenced by file path on the user's computer. Ossiframe does not copy them, and it does not generate SSH keys on the desktop.
- The server form offers the private keys found in `~/.ssh` through one typed, read-only command, `list_ssh_keys`. It takes no input, reads only the first line of files directly inside `~/.ssh` (or links that resolve inside it), and returns file names, paths and a key type guess. It never returns, logs or sends key contents.
- Secrets live only in the OS keychain, under the app's identifier as the service name. The keychain is reached through `keyring-core`, and only the macOS login keychain has a backend in this release. On other platforms the keychain is reported as unavailable, so nothing can be saved there. They never go to SQLite, logs, IPC responses, reports or `Debug` output.
- Pinned host keys are public data and are stored in SQLite.
- Per-app database passwords are generated by the `app-deploy` module (40 alphanumeric characters), sent to the server over stdin and written to the app's `.env` (mode 0600). Deploy keys for private repositories are generated on the server as the app user (`ssh-keygen`, ed25519). The private key stays on the server and only the `.pub` file is read.
- Secrets reach remote commands through `CommandSpec` stdin (up to 1 MiB), never through argv.
- Losing a keychain entry is recovered with the original credentials or the provider console.
## Host keys
The first connection shows the server's fingerprint and sends nothing until the user trusts it. A changed key blocks the connection before any credential is sent. Replacing the pinned key needs a typed confirmation of the host name. Changing a server's host or port removes its pinned key.
Git hosts used by deployments are pinned separately in the app user's `known_hosts` (shipped keys for known hosts, or scanned keys the user confirmed). Git runs with `StrictHostKeyChecking=yes`.
## AI assistant data flow (optional)
The assistant is not verified with a real provider key. Without a saved key, nothing below happens.
- **Test connection.** In AI settings, **Test connection** is a user click that sends one fixed question ("Are you there?") to the saved provider. It sends no server data, runs no tool, needs no consent and keeps no conversation. Its result is a short message without the key or any provider error body.
- **What leaves the machine.** Only when you click an assistant button or send a message, the app sends the selected context and the results of read-only tools to the provider you chose (Anthropic, OpenAI or Amazon Bedrock) over HTTPS, to that provider's fixed host. For Bedrock the host is `bedrock-runtime.<region>.amazonaws.com` for the region you saved; the region is validated to letters, digits and `-`, so the host cannot leave `amazonaws.com`, and the consent is per region. The Bedrock API key is sent only as a bearer token to that host, is limited by AWS to Bedrock actions, and is stored in the OS keychain like the other keys. The frontend cannot set a URL, a prompt template, a tool name or a command.
- **Consent.** Before the first request for a server and provider, a dialog shows what is sent. Nothing is sent until you accept. You can withdraw consent. You can view the exact data sent with each answer, and each answer lists its evidence sources.
- **Redaction.** By default the connection address, server IPs and hostname are replaced with placeholders. The app never sends `.env` keys or values, database passwords, API keys, private keys, the SSH key path or the SSH username. Log lines get best-effort secret masking, and lines with authentication headers are dropped. Masking is pattern-based and can miss a secret.
- **Logs.** Log tools (service logs, NGINX error log) are offered to the provider only after a separate consent choice, which is off by default.
- **API key.** Stored only in the OS keychain, in the entry `ai-key:<provider>` under the app's service name. The IPC can set, check and delete a key but never read it. The key is loaded per request, sent only in the auth header, and never written to SQLite, logs, IPC responses or `Debug` output.
- **Tools.** The app lists its tools explicitly. They are read-only operations run through the read-only executor. Doctor lists the `linux-inventory` and `linux-audit` operations. Deploy lists the `linux-inventory` operations. The assistant never runs a command it recommends and never creates, approves or runs a plan.
- **No automatic requests.** Opening a page, connecting, finishing a scan, an operation failing or a timer never contacts a provider. A failed request is not retried.
- **Limits per question.** 8 tool calls, 9 provider requests, 128 KiB sent, 60 s per request, 3 minutes in total. You can cancel at any time. Conversations stay in memory and are cleared on disconnect, Clear or exit.
- **Untrusted content.** Context and tool results are sent marked as untrusted data. They cannot add tools or change limits.
## Application HTTPS
Enable HTTPS (Deploy; **implemented, not verified on a real server**) makes the server contact Let's Encrypt through Certbot, over the HTTP-01 challenge, for the application's domain and the contact email you enter. The email is stored locally with nothing else about the certificate, and is not a secret. Ossiframe writes the site file itself and never reads, copies, logs or stores the private key or the certificate contents. The remote commands are fixed argument lists with a validated domain and email, and Certbot comes from the Ubuntu archive only. No new command returns a secret, and Doctor has none of these commands.
## Opt-in tools
Each tool below is excluded from Doctor (see [Doctor guarantees](#doctor-guarantees)), from the AI assistant and from the operation engine. Generated apps get each only through a generator flag. Each is partly verified ([Compatibility](compatibility.md)).
### Interactive terminal (`ssh-terminal`)
The one exception to "no generic shell over IPC".
- **User-driven only.** A session is a PTY channel inside `ossiframe-ssh`, driven by the user's keystrokes and pastes. Modules, the operation engine and the AI assistant cannot write to it.
- **Not logged or stored.** Terminal input and output never go to logs, SQLite or IPC errors. Output reaches the webview only through the channel given to `terminal_open`.
- **Bounded.** Limits apply to write and resize sizes, and to sessions per server and in total. Output is flow-controlled: at most 256 KiB may be sent to the view before xterm's write callbacks acknowledge it, and the SSH reader waits meanwhile.
- **Lifetime.** Sessions close on disconnect, host identity change, server removal and app exit.
- **Clipboard** is used only on an explicit user action. Multi-line paste asks for confirmation.
- A terminal can run any command the SSH user can. It does not use the plan and approval engine, and it can change the server in ways Ossiframe does not track.
### SSH filesystem (`ssh-filesystem`)
The one exception to "no generic file access over IPC", and the second exception (after the terminal) to "remote work goes through the Core executor".
- **SFTP, not shell.** A file session is an SFTP subsystem channel inside `ossiframe-ssh` on the existing connection. It sends typed SFTP requests (`russh-sftp`), runs as the SSH user, and never uses `sudo` or a shell command.
- **User-driven only.** Only the Files page calls the `files_*` commands. The module registers no operations, so plans, the operation engine and the AI assistant cannot reach it. The Files page has no AI action.
- **Read-only by default.**
  - Write commands are compiled only with the module's `write` feature: Deploy, and generated apps with `--enable-file-write`.
  - Builds without the feature refuse read/write mode.
  - Every server's file session starts read-only and returns to read-only on every new connection.
- **Exclusive with operations.** One per-server registry, shared with the provisioning engine, keeps file writes and managed operations apart under one mutex. An operation cannot start while a write or upload runs, and a write cannot start while an operation is claimed or unresolved.
- **SSH access protection (best-effort).**
  - Delete, rename and move are refused for `~/.ssh`, anything inside it and every folder that contains it.
  - New entries and uploads into `~/.ssh` are refused.
  - Paths are compared after resolving the parent with `realpath`, so a symlinked `~/.ssh` and alias folders are covered.
  - The protection is not race-proof, because the server can change between the check and the request.
  - A custom `AuthorizedKeysFile` location is not detected.
- **No silent overwrite.**
  - Uploads write to a uniquely named remote temporary file created with O_EXCL, then rename it, which refuses an existing target. Replacing an existing file needs the user's confirmation and the server's atomic `posix-rename`.
  - Downloads write to a uniquely named local temporary file created with `create_new`. They replace an existing local file only if the user confirmed that in the save dialog.
- **Bounded.**
  - Listings stop collecting at 10,000 entries, and previews stop at 256 KiB.
  - At most 2 transfers run per server and 4 in total, and 50 finished transfers are kept.
  - Special files (FIFOs, sockets, devices) are refused for preview and download.
- **Local paths stay in Rust.** Rust opens the save and open dialogs. The frontend never sends or receives a local path, and no window is granted `dialog:` permissions.
- **Not logged or stored.** File contents, previews and transfer data never go to logs, SQLite or IPC errors. Previews render as plain text.
- Changes made on the Files page apply directly as the SSH user. Ossiframe does not track or undo them, and the page says so.
### SSH tunnels (`ssh-tunnel`)
- **Not read-only.** Forwarding gives local programs a network path to a service as seen from the server. A database client, admin tool or HTTP client used through a tunnel can change that service, and Ossiframe does not see, review or track the traffic. Tunnels are not tied to the operation lock.
- **Local forwarding only.** Each connection is a `direct-tcpip` channel inside `ossiframe-ssh` on the existing connection. There is no reverse forwarding, no SOCKS or dynamic forwarding, and no remote command.
- **Loopback listeners only.** Listeners bind to `127.0.0.1`, a constant; no command or Rust API accepts a bind address. Any program on this computer can connect to a running tunnel's port, so loopback is not authentication. The page says so.
- **User-started.** Tunnels start and stop only on the user's action or an explicit call by the app's own code. Nothing starts on connect, nothing reconnects, and nothing runs after the app exits.
- **Bounded.**
  - Running tunnels: 8 per server and 16 in total.
  - Connections: 16 per tunnel and 64 in total, pending channel opens included.
  - Saved tunnels: 32 per server.
  - Stop cancels pending opens and connections and releases the port before it returns.
- **Cleanup.** Disconnect, connection loss, server removal and host key change stop every tunnel of that server.
- **Not logged or stored.** Forwarded data is never logged, stored or inspected; only byte counts are kept. Saved tunnels hold no secrets.
- **AI isolation.** The module registers no operations and the page has no AI action.
## Module composition
- **Same code in every app.** Doctor's audit UI and report export live in `linux-audit`, and Deploy's `app_*` commands in `app-deploy`. Doctor, Deploy and generated apps use the same code.
- **Read-only audit.** `linux-audit` needs no flag. Its two report commands build and save reports only, and Rust opens the save dialog.
- **Explicit deployment opt-in.** A generated app gets `app-deploy` only with `--enable-app-deploy` and `--enable-provisioning`.
- **One engine.** `app-deploy`'s setup registers the single provisioning engine with the application-aware provisioner and the shared activity registry.
## Polling priority
Monitoring and log polls are read-only, unprivileged and low priority. A poll tick is skipped while other work runs on the same server, and polling stops when the page is hidden, unmounted or the server disconnects. History and log text are kept in memory only.
## Privilege
| Identity                                      | Privilege                                                                          |
| --------------------------------------------- | ---------------------------------------------------------------------------------- |
| SSH user (Doctor)                             | `Privilege::User` only. No sudo. Root-only reads are not performed.                |
| SSH user (Deploy provisioning and deployment) | Passwordless sudo through `sudo -n`. This is effectively root, and Deploy says so. |
| Per-app Linux user                            | No sudo. Created by `app-deploy`. Runs application code.                           |

Ossiframe creates no dedicated management user and generates no management key. It uses the SSH user the person provides.
### Privilege model
- Only passwordless sudo is supported. There is no sudo password path.
- Privileged commands are `Privilege::Root` specs: an absolute program path, rendered as `'/usr/bin/sudo' '-n' '--' '<program>' ...`. `sudo -n` fails instead of prompting. Every word is individually quoted. The one privileged command before approval is the preflight probe `/usr/bin/sudo -n -- /usr/bin/true`. A non-zero exit is never read as passwordless.
- Passwordless sudo is root-equivalent.
What enforces this, in layers:
1. **Registered modules.** An app can run only the modules it registers. `ubuntu-provisioning` registers zero `run_operation` operations.
2. **Typed IPC.** The ten `provision_*` commands take ids, component ids and a digest. They take no program, argv, path or privilege. They exist only when an app enables the `provisioning` feature, calls `provisioning::setup`, and lists them in its handler, `build.rs` manifest and capability file.
3. **Opt-in.** Deploy enables provisioning. Doctor does not. Generated apps get it only with `--enable-provisioning`.
4. **`ReadOnly` guard on `run_operation`.** Modules get an executor that rejects every privilege except `User` with `PrivilegeDenied` before anything is sent.
5. **Approval binding.** Privileged work runs only from an `ApprovedPlan`, built only by the plan store after the approval checks. The backend runs its own stored plan, not content from the frontend.
Limits:
- Modules are trusted compiled code and are not sandboxed. Trusted Rust code can build its own executor and call `sudo`. The `ReadOnly` guard checks the `Privilege` field only. It does not classify commands and does not stop a user-level command from changing server state.
- The plan digest binds consent to what the user saw and detects tampering with a stored plan. It does not protect against a compromised frontend or a compromised desktop.
- The remote lock is cooperative. It excludes other Ossiframe instances only. It does not stop a person or another tool from running apt. A reboot clears it.
- APT installs transitive dependencies and runs maintainer scripts as root. The package source allowlist (Ubuntu archive hosts) and the candidate gate limit where packages come from. They do not limit what the packages' scripts do. The plan lists this before approval.
- Ossiframe does not roll back, does not run `dpkg --configure -a`, does not remove packages and never terminates apt, dpkg or a step unit.
- Operation history stores bounded, best-effort redacted output and no secrets.
### Verification status
- **Partly verified:** one full base-stack install on a fresh Ubuntu 24.04 server, with the `sudo -n` preflight probe, the allowlisted package sources, the remote lock held and released, and every component verified. See [s04-infrastructure-provisioning.md](verification/s04-infrastructure-provisioning.md) and [s05-application-deployment.md](verification/s05-application-deployment.md) (one static app).
- **Pending:** recovery checks (verify-only re-run, UnknownOutcome reconcile after a disconnect, lock contention). See [known-limitations.md](known-limitations.md).
## Main threats and controls
| Threat                             | Control                                                                                                                                              |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Compromised frontend runs commands | Typed IPC; plan then approve for mutations; backend executes only what it planned                                                                    |
| SSH impersonation                  | Host key pinning; fingerprint shown before first trust; hard fail on change                                                                          |
| Credential theft                   | Keychain only; redaction; no secrets in logs, IPC or SQLite; secrets over stdin, not argv                                                            |
| Command injection                  | Validated types; argv-based commands; one quoting function with focused tests                                                                        |
| Path traversal                     | Paths built from validated names under fixed roots                                                                                                   |
| Malicious server output            | Bounded parsing; size caps; text rendering                                                                                                           |
| Malicious repository content       | Runs as the per-app user only                                                                                                                        |
| Broken config                      | Backup, validate (`nginx -t`), reload, verify, restore on failure                                                                                    |
| Concurrent changes                 | Per-server remote lock unit (cooperative, Ossiframe-only); one active operation per server locally                                                   |
| Unknown outcome retried            | `UnknownOutcome` state; no automatic retry; read-only reconcile; user-initiated mark-resolved gated on fresh evidence                                |
| SSH or firewall lockout            | Never remove the last working access path; Files refuses changes to `~/.ssh`; Ossiframe makes no firewall changes                                    |
| Public database exposure           | Bind to localhost by default; Doctor flags public bindings                                                                                           |
| Supply chain                       | Committed lockfiles, `cargo audit`, pinned CI actions                                                                                                |
| Leaky reports                      | Reports exclude secrets, key paths and the SSH username; "Omit connection address" is optional. Reports are not anonymized, so review before sharing |
| Data sent to an AI provider        | Opt-in key; per server and provider consent; redaction; log consent off by default; user-triggered only; read-only tools; HTTPS to a fixed host      |
Out of scope: malware already running as the user on the desktop; kernel-level isolation between hosted apps.
