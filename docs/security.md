# Security

Ossiframe apps hold credentials that are often root-equivalent. Controls below are design and implementation facts unless marked verified in `docs/verification/`. Live behaviour of provisioning (S04) is pending verification.

## Trust boundaries

| Boundary                      | Rule                                                                                                                                                               |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| WebView → Rust backend        | Typed, intent-level IPC only. Backend validates every field. No command returns a secret. No generic shell or file IPC. Minimal Tauri capabilities and strict CSP. |
| Rust → keychain               | Only `ossiframe-desktop`'s vault code reads or writes secrets.                                                                                                     |
| Rust → SQLite                 | No secrets stored.                                                                                                                                                 |
| Rust → AI provider (optional) | HTTPS to a fixed host, user-triggered, after consent, with redacted data. See [AI copilot data flow](#ai-copilot-data-flow-s07-optional).                          |
| Desktop → server              | SSH with a pinned host key. Remote output is untrusted input, rendered as text.                                                                                    |
| Management user → app users   | Application code (deploy scripts, Composer, Artisan) never runs as root.                                                                                           |
| Server → internet             | Packages from the Ubuntu archive only, until a decision adds another source.                                                                                       |

## Credentials

- Generated management keys are Ed25519 and stored in the OS keychain.
- Imported keys may be referenced by file path instead of copied.
- Bootstrap passwords stay in memory unless the user chooses to save them.
- Per-app database passwords are generated and written to the server's `.env` (mode 0600).
- Pinned host keys are public data and are stored in SQLite.
- Losing a keychain entry is recovered through the user's original credentials or provider console.

## AI copilot data flow (S07, optional)
Not verified live yet. Without a saved key nothing below happens.
- **What leaves the machine.** Only when you click a copilot button or send a message, the app sends the selected context and the results of read-only tools to the provider you chose (Anthropic or OpenAI) over HTTPS, to that provider's fixed host. The frontend cannot set a URL, a prompt template, a tool name or a command.
- **Consent.** Before the first request for a server and provider, a dialog shows what is sent. Nothing is sent until you accept. You can withdraw consent. You can view the exact data sent with each answer, and each answer lists its evidence sources.
- **Redaction.** By default the connection address, server IPs and hostname are replaced with placeholders. The app never sends `.env` keys or values, database passwords, API keys, private keys, the SSH key path or the SSH username. Log lines get best-effort secret masking, and lines with authentication headers are dropped. Masking is pattern-based and can miss a secret.
- **Logs.** Log tools (service logs, NGINX error log) are offered to the provider only after a separate consent choice, which is off by default.
- **API key.** Stored only in the OS keychain, under the app's service name, in the entry `ai-key:<provider>`. The IPC can set, check and delete a key but never read it. The key is loaded per request, sent only in the auth header, and never written to SQLite, logs, IPC responses or `Debug` output.
- **Tools.** The app lists its tools explicitly. They are read-only operations run through the read-only executor. Doctor lists the `linux-inventory` and `linux-audit` operations. Deploy lists the `linux-inventory` operations. The copilot never runs a command it recommends and never creates, approves or runs a plan.
- **No automatic requests.** Opening a page, connecting, finishing a scan, an operation failing or a timer never contacts a provider. A failed request is not retried.
- **Limits per question.** 8 tool calls, 9 provider requests, 128 KiB sent, 60 s per request, 3 minutes in total. You can cancel at any time. Conversations stay in memory and are cleared on disconnect, Clear or exit.
- **Untrusted content.** Context and tool results are sent marked as untrusted data. They cannot add tools or change limits.
## Interactive terminal (S08, ADR-0008, opt-in)
Not verified live yet. The `ssh-terminal` module is the one exception to "no generic shell over IPC".
- **User-driven only.** A session is a PTY channel inside `ossiframe-ssh`, driven by the user's keystrokes and pastes. Modules, the operation engine, the AI copilot and Doctor cannot write to it, and `ssh-terminal` is never an AI tool.
- **Not in Doctor.** Doctor does not depend on the module or enable the `terminal` features of `ossiframe-desktop` or `ossiframe-ssh`. Doctor's drift tests and the CI dependency and feature guards check this. Generated apps get it only with `--enable-terminal`.
- **Not logged or stored.** Terminal input and output are never written to logs, SQLite or IPC errors. Output reaches the webview only through the channel given to `terminal_open`.
- **Bounded.** Limits apply to write and resize sizes, and to sessions per server and in total. Output is flow-controlled: at most 256 KiB may be sent to the view before xterm's write callbacks acknowledge it, and while the backend waits the SSH reader waits too, so a fast producer cannot grow memory.
- **Lifetime.** Sessions close on disconnect, host identity change, server removal and app exit.
- **Clipboard** is used only on an explicit user action (copy selection, paste). Multi-line paste asks for confirmation.
- A terminal can run any command the SSH user can. It does not use the plan and approval engine, and it can change the server in ways Ossiframe does not track.

## SSH filesystem (S10, ADR-0009, opt-in)
Not verified live yet. The `ssh-filesystem` module is the one exception to "no generic file access over IPC", and the second exception (after the terminal) to "remote work goes through the Core executor".
- **SFTP, not shell.** A file session is an SFTP subsystem channel inside `ossiframe-ssh` on the existing connection. It sends typed SFTP requests (`russh-sftp`), runs as the SSH user, and never uses `sudo` or a shell command.
- **User-driven only.** Only the Files page calls the `files_*` commands. The module registers no operations, so plans, the operation engine and the AI copilot cannot reach it. The copilot's tool allowlist rejects it, and the Files page has no AI action.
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
  - Downloads write to a uniquely named local temporary file created with `create_new`. They replace an existing local file only if the user confirmed that in the save dialog; otherwise finalizing fails if a file appeared at the target.
- **Bounded.**
  - Listings stop collecting at 10,000 entries, and previews stop at 256 KiB.
  - At most 2 transfers run per server and 4 in total, and 50 finished transfers are kept.
  - Special files (FIFOs, sockets, devices) are refused for preview and download.
- **Local paths stay in Rust.** Rust opens the save and open dialogs. The frontend never sends or receives a local path, and no window is granted `dialog:` permissions.
- **Not logged or stored.** File contents, previews and transfer data are never written to logs, SQLite or IPC errors. Previews render as plain text.
- **Not in Doctor.** Doctor does not depend on the module or enable the `files` or `sftp` features. Doctor's drift tests and the CI dependency and feature guards check this.
- Changes made on the Files page apply directly as the SSH user. Ossiframe does not track or undo them, and the page says so.
## SSH tunnels (S11, ADR-0010, opt-in)
Not verified live yet.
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
- **AI isolation.** The module registers no operations, the copilot's tool allowlist rejects it, and the page has no AI action.
- **Not in Doctor.** Doctor does not depend on the module or enable the `forward` or `tunnels` features; drift tests and a CI guard check this. Generated apps get tunnels only with `--enable-tunnels`.
## Reusable audit and deployment modules (S13)
- **Same code in every app.** Doctor's audit UI and report export now live in `linux-audit`, and Deploy's `app_*` commands in `app-deploy`. Doctor, Deploy and generated apps use the same code, with every S03 and S05 safety rule unchanged.
- **Read-only audit.** `linux-audit` needs no flag. Its two report commands build and save reports only, and Rust opens the save dialog.
- **Explicit deployment opt-in.** A generated app gets `app-deploy` only with `--enable-app-deploy` and `--enable-provisioning`.
- **One engine.** Its setup registers the single provisioning engine with the application-aware provisioner and the shared activity registry.
- **Doctor unchanged.** Doctor still has no `app_*`, `provision_*`, `files_*`, `tunnel_*` or `terminal_*` command; drift tests and the CI guards check this.
## Polling priority (S08)
Monitoring and log polls are read-only, unprivileged and low priority. A poll tick is skipped while other work runs on the same server, and polling stops when the page is hidden, unmounted or the server disconnects. History and log text are kept in memory only.

## Privilege

| Stage                | Identity                                          | Privilege                                                                       |
| -------------------- | ------------------------------------------------- | ------------------------------------------------------------------------------- |
| Bootstrap (Deploy)   | Credentials the user provides                     | Root or sudo                                                                    |
| Management (Deploy)  | Dedicated management user (proposed: `ossiframe`) | Passwordless sudo via `sudo -n`. This is effectively root, and the docs say so. |
| Application          | Per-app Linux user                                | No sudo                                                                         |
| Diagnostics (Doctor) | User's chosen account                             | No sudo by default. Root-only reads are opt-in.                                 |

### Privilege model (S04)

- Only passwordless sudo is supported. There is no sudo password, and no stdin path.
- Privileged commands are `Privilege::Root` specs: an absolute program path, rendered as `'/usr/bin/sudo' '-n' '--' '<program>' ...`. `sudo -n` fails instead of prompting. Every word is individually quoted. The one privileged command before approval is the preflight probe `/usr/bin/sudo -n -- /usr/bin/true`. A non-zero exit is never read as passwordless.
- Passwordless sudo is root-equivalent. Deploy's UI says so.

What enforces this, in layers:

1. **Registered modules.** An app can run only the modules it registers. `ubuntu-provisioning` registers zero `run_operation` operations.
2. **Typed IPC.** The ten `provision_*` commands take ids, component ids and a digest. They take no program, argv, path or privilege. They exist only when an app enables the `provisioning` feature, calls `provisioning::setup`, and lists them in its handler, `build.rs` manifest and capability file. Doctor does none of these; drift tests assert it.
3. **Provisioning is opt-in.** Deploy enables it. Doctor does not. Generated apps get it only with `--enable-provisioning`.
4. **`ReadOnly` guard on `run_operation`.** Modules get an executor that rejects `Privilege::Root` with `PrivilegeDenied` before anything is sent.
5. **Approval binding.** Privileged work runs only from an `ApprovedPlan`, built only by the plan store after the approval checks. The backend runs its own stored plan, not content from the frontend.

Limits, stated plainly:

- Modules are trusted compiled code and are not sandboxed. Trusted Rust code can build its own executor and call `sudo`. The `ReadOnly` guard checks the `Privilege` field only. It rejects only `Privilege::Root`. It does not classify commands and does not stop a user-level command from changing server state.
- The plan digest binds consent to what the user saw and detects tampering with a stored plan. It does not protect against a compromised frontend or a compromised desktop.
- The remote lock is cooperative. It excludes other Ossiframe instances only. It does not stop a person or another tool from running apt. A reboot clears it.
- APT installs transitive dependencies and runs maintainer scripts as root. The package source allowlist (Ubuntu archive hosts) and the candidate gate limit where packages come from. They do not limit what the packages' scripts do. The plan lists this before approval.
- Ossiframe does not roll back, does not run `dpkg --configure -a`, does not remove packages and never terminates apt, dpkg or a step unit.
- Operation history stores bounded, best-effort redacted output and no secrets.

## Main threats and controls

| Threat                             | Control                                                                                                                                         |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Compromised frontend runs commands | Typed IPC; plan then approve for mutations; backend executes only what it planned                                                               |
| SSH impersonation                  | Host key pinning; fingerprint shown before first trust; hard fail on change                                                                     |
| Credential theft                   | Keychain only; redaction; no secrets in logs, IPC or SQLite                                                                                     |
| Command injection                  | Validated types; argv-based commands; one quoting function with focused tests                                                                   |
| Path traversal                     | Paths built from validated names under fixed roots                                                                                              |
| Malicious server output            | Bounded parsing; size caps; text rendering                                                                                                      |
| Malicious repository content       | Runs as the per-app user only                                                                                                                   |
| Broken config                      | Backup, validate (`nginx -t`), reload, verify, restore on failure                                                                               |
| Concurrent changes                 | Per-server remote lock unit (cooperative, Ossiframe-only); one active operation per server locally                                              |
| Unknown outcome retried            | `UnknownOutcome` state; no automatic retry; read-only reconcile; user-initiated mark-resolved gated on fresh evidence                           |
| SSH or firewall lockout            | Confirm a second working session before committing; never remove the last working access path                                                   |
| Public database exposure           | Bind to localhost by default; Doctor flags public bindings                                                                                      |
| Supply chain                       | Committed lockfiles, `cargo audit`, pinned CI actions                                                                                           |
| Leaky reports                      | Redact secrets and env values in exports                                                                                                        |
| Data sent to an AI provider        | Opt-in key; per server and provider consent; redaction; log consent off by default; user-triggered only; read-only tools; HTTPS to a fixed host |

Out of scope: malware already running as the user on the desktop; kernel-level isolation between hosted apps.

## Reporting

A `SECURITY.md` with a private reporting channel will be added before the first release.
