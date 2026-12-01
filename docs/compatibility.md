# Compatibility

This page lists what was tested and where. Each row links to its evidence. Anything not listed is not claimed.

Status words: **Verified live** (ran on a real machine or server, with a record), **Partly verified** (some behavior ran, the rest did not), **Implemented** (code targets it, not run), **Not verified**. Open gaps are in [known-limitations.md](known-limitations.md).

## Not claimed

- Platforms other than macOS on Apple Silicon: Intel macOS, Windows and Linux desktops. Release builds are Apple Silicon only ([install.md](install.md)). Windows is only built in CI, as the table below says.
- Server operating systems other than Ubuntu 24.04. Ubuntu 26.04 and other distributions are untested. Ubuntu 24.04 comes first and 26.04 only after verification.
- PostgreSQL. MySQL is the first database.
- Password authentication and passphrase-protected keys (not run on a real server).

## Workstation

| Item                                           | Tested                                                                                                                           | Status          | Evidence                                                                                                                                      |
| ---------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- | --------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS, Apple Silicon (aarch64)                 | Development builds of Doctor and generated apps ran against a real server. OS version not recorded.                              | Partly verified | [S01](verification/s01-skeleton-foundation.md), [S02](verification/s02-modules-and-generator.md), [S03](verification/s03-ossiframe-doctor.md) |
| Release `.dmg` and `.app.zip` on macOS         | Built by CI, ad-hoc signed, published as v0.1.0 (2026-12-01). Checksums verified. The maintainer downloaded, installed and opened both builds on their own macOS account and saw the "Apple could not verify" prompt. Not run on a clean macOS user. | Partly verified | [S06](verification/s06-distribution-and-verification.md)                                                                                      |
| Windows x64 (CI only)                          | Doctor and Deploy build with `tauri build --no-bundle` and the `ossiframe-cli` tests pass on a CI runner (2026-11-30). The apps were never run, and there is no Windows keychain backend. | Partly verified | [Windows build check](https://github.com/shojibur/Ossiframe/actions/runs/46360723212) |
| CI (`macos-26`, `ubuntu-24.04` for shellcheck) | Checks and generated-project builds passed                                                                                       | Verified live   | [S06](verification/s06-distribution-and-verification.md)                                                                                      |
| Toolchain                                      | rustc 1.100.0, Node 24.13.0, pnpm 11.22.0, TypeScript 6.0.3, Tauri 2.12.7, russh 0.65.4                                          | Recorded        | [S01](verification/s01-skeleton-foundation.md)                                                                                                |

## Server

All live runs used disposable AWS Lightsail instances running Ubuntu 24.04.5 LTS on x86_64.

| Capability                                                                        | Server                                             | Status                                                                                                               | Evidence                                               |
| --------------------------------------------------------------------------------- | -------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| SSH connection, host key pinning, key authentication (RSA key, no passphrase)     | Ubuntu 24.04.5, OpenSSH 9.6p1-3ubuntu13.20         | Partly verified (changed host key, replacement and passphrase key not run)                                           | [S01](verification/s01-skeleton-foundation.md)         |
| Doctor discovery and audit, read-only, non-root user, no sudo                     | Ubuntu 24.04.5, systemd 255, kernel 7.0.0-1014-aws | Verified live                                                                                 | [S03](verification/s03-ossiframe-doctor.md)            |
| Generated apps (local and published-revision builds) connect and read inventory   | Same server                                        | Verified live (2026-11-25)                                                                                           | [S02](verification/s02-modules-and-generator.md)       |
| Provisioning preflight (read-only plus `sudo -n` probe)                           | Same 512 MB server                                 | Verified live                                                                                                        | [S04](verification/s04-infrastructure-provisioning.md) |
| Provisioning install through Deploy: git, nginx, PHP and PHP-FPM, Composer, MySQL | Fresh Ubuntu 24.04 Lightsail server, 2 GB          | Partly verified (one install; recovery, lock and verify-only paths not run)                                          | [S04](verification/s04-infrastructure-provisioning.md) |
| Enable HTTPS through Deploy (Certbot, HTTP-01, TLS site, redirect, renewal checks) | None yet | Implemented, not verified (needs a domain you own pointing at a disposable server) | [S18](verification/s18-https-certificates.md) |
| Static site deployment through Deploy, release switch and HTTP check              | Server provisioned in S04                          | Partly verified (one static site, 2026-11-28; Laravel, private repositories, redeploy, rollback and removal not run) | [S05](verification/s05-application-deployment.md)      |
| Doctor Monitoring (live metrics, in-memory history) and Logs (journal read) | Ubuntu 24.04.5, the disposable Lightsail server | Partly verified (2026-11-30: live tiles and history charts, a journal read of 500 lines; the process list, pause and interval changes, live tail, export and file log sources were not run) | [S14](verification/s14-release-readiness.md) |
| Deploy Files (read-only browse), Tunnels (start), Terminal (open, type), Provisioning Software tab | Ubuntu 24.04.5, the disposable Lightsail server | Partly verified. On 2026-11-30: a `/var` listing, one tunnel listening, a terminal session running commands, and the installed components with versions. Not run: transfers, write mode, a client through a tunnel, and the terminal's resize, paste and full screen. The first release build showed terminal text without a monospace font or colours. The fix was checked in the macOS web engine with the release security policy, and has not yet been confirmed in the published build against a server | [S14](verification/s14-release-readiness.md) |
| AI assistant                                                                        |                                                    | Not verified | [known-limitations.md](known-limitations.md) |

## Versions observed on servers

| Software        | Version                      | Where observed                                                                                      |
| --------------- | ---------------------------- | --------------------------------------------------------------------------------------------------- |
| Ubuntu          | 24.04.5 LTS                  | [S01](verification/s01-skeleton-foundation.md), [S03](verification/s03-ossiframe-doctor.md)         |
| OpenSSH server  | 9.6p1-3ubuntu13.20           | [S01](verification/s01-skeleton-foundation.md)                                                      |
| systemd         | 255 (255.4-1ubuntu8.18)      | [S03](verification/s03-ossiframe-doctor.md)                                                         |
| git             | 2.43.0 (1:2.43.0-1ubuntu7.4) | [S03](verification/s03-ossiframe-doctor.md), [S04](verification/s04-infrastructure-provisioning.md) |
| NGINX           | 1.24.0-2ubuntu7.21           | [S04](verification/s04-infrastructure-provisioning.md)                                              |
| PHP and PHP-FPM | 8.3.6-0ubuntu0.24.04.14      | [S04](verification/s04-infrastructure-provisioning.md)                                              |
| Composer        | 2.7.1-2                      | [S04](verification/s04-infrastructure-provisioning.md)                                              |
| MySQL           | 8.0.46-0ubuntu0.24.04.5      | [S04](verification/s04-infrastructure-provisioning.md)                                              |

## Observed behavior on Ubuntu 24.04.5

- `systemctl list-units --type=service --all --no-pager --output=json` works on systemd 255. Older systemd versions may lack `--output=json` and were not tested.
- As a non-root user, `ss -p` shows no process names. Doctor shows these sockets as "process not visible".
- `/etc/ssh/sshd_config` and `sshd_config.d/*.conf` were world-readable on this image. Effective settings (`sshd -T`) need root and were not collected.
- `dpkg --audit` fails for a non-root user on this image (permission denied on the dpkg lock file), so the preflight derives dpkg health from an unprivileged `dpkg-query` listing instead ([S04](verification/s04-infrastructure-provisioning.md)).
