# S18 HTTPS and certificates: verification

Status: **Implemented; not verified on a real server.** Rust, TypeScript, generator and documentation checks passed on macOS Apple Silicon on 2026-11-30. No certificate was requested, no HTTPS site was written to a server, and Certbot was not installed through the app. Nothing here claims otherwise.

## Why it exists

During the release checks, a static site created through Deploy answered on `http://` and not on `https://`, with ports 80 and 443 open. The cause was the code, not the firewall: the generated NGINX site listened on port 80 only, and no certificate was ever requested. S18 adds an opt-in operation that does it.

## What was built

- **Module `app-deploy`, `https.rs`.** The enable plan, the disable plan, the gates, the post-run checks and the certificate end date read. The HTTP-only site is byte for byte what a create writes (a test asserts it); the new site modes are a challenge variant and a TLS variant.
- **Enable plan.** Verify the app user; a read-only preflight (the site carries this app's marker, `nginx -t` passes, the domain resolves to the server's address, an active `ufw` allows ports 80 and 443); install Certbot from the Ubuntu archive only when missing (`apt-get update`, then `install certbot`, as durable steps); create the challenge folder; write the HTTP site with the challenge location; `certbot certonly --webroot` (HTTP-01, a deploy hook that reloads NGINX); write the TLS site and the redirect. Each site write keeps a backup, tests with `nginx -t`, reloads, and restores the previous file when the test fails.
- **Checks after the run.** `https://<domain>/` answers from this application's site with a certificate that verifies for the name (essential); `http://` redirects to `https://` (essential); `certbot.timer` is enabled and `certbot renew --dry-run` succeeds (warnings, not failures).
- **Disable plan.** Writes the HTTP-only site back and keeps the certificate. Removing an application that has HTTPS adds a step that deletes its certificate and cannot fail the removal.
- **Local record.** One table `app_https` (migration 4). It follows the site-write step, not the verdict: a run that wrote the TLS site and then failed a check still serves it, and the record says so.
- **Commands.** `app_enable_https_plan(appId, email, hsts)`, `app_disable_https_plan(appId)`, `app_https_status(appId)`. Typed values only: the email passes a strict grammar, the domain is the app's validated domain.
- **Provisioning.** Optional component `certbot` (package `certbot`, requires `nginx`, not in the default selection).
- **UI.** An HTTPS section on the application's Settings tab, the plan review dialog, and the address on the Overview tab shows `https://` once enabled.

## Decisions that differ from the first draft of the spec

- The `python3-certbot-nginx` package is not installed. The webroot method needs no plugin, and Ossiframe writes the site file, so Certbot never edits NGINX.
- The TLS site does not include Certbot's `options-ssl-nginx.conf` or DH parameters, because `certonly` does not create them. The protocols, session settings and ciphers are written in the site itself (TLS 1.2 and 1.3, the distribution's default ciphers).
- Issuing is an extra intermediate step: the HTTP site gets the challenge location first, so the certificate authority can reach the challenge file before any TLS exists.
- A failed renewal test is a visible warning on the result, not a failed operation.

## Checks that ran

| Check | Result |
| ----- | ------ |
| `cargo test --workspace --all-features` | pass (including 17 tests in `https`, 4 command tests, store and provisioning tests) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --check` | clean |
| `pnpm typecheck`, `pnpm lint`, `pnpm build` | pass |
| Drift tests: command lists in `build.rs`, the capability file, `lib.rs` and the generator agree; Doctor registers none of the new commands | pass |
| Email grammar rejects an empty value, a missing domain, a leading `-` or `.`, spaces, `;`, a newline and `-d evil.com` smuggled after the address | pass |
| The issue step is HTTP-01 with `--webroot` for the one domain, with no `--manual` or DNS plugin; the install step is one fixed archive package, with no snap, curl, pip or PPA | pass |
| The TLS site: marker first, redirect that keeps the challenge path, certificate paths for the domain, no file Certbot may not have written, HSTS only when chosen | pass |
| Preflight refuses an edited site, a domain that resolves to another address, and an active firewall without port 80 or 443; compares a server addressed by name through its own resolution | pass (fake server output) |
| After the run: a certificate that does not verify, a missing redirect and a missing app header fail; a failing renewal test is only a warning | pass (fake server output) |
| Remove with HTTPS adds the certificate deletion right after the site; a certificate that cannot be deleted does not fail the removal | pass |

## Not verified

Everything on a real server. The packages `certbot` (name, archive component, `certbot.timer` shipped and enabled) are assumed from the Ubuntu 24.04 archive and not yet confirmed. Not run: the DNS and `ufw` checks on a real server, Certbot's output and exit codes, the `--deploy-hook` reload on renewal, the TLS site under NGINX 1.24, the redirect, and the post-run checks against a live site. Not covered: the provider firewall (it cannot be read from the server), certificates for names Let's Encrypt refuses (shared names such as `sslip.io` may be rate limited), wildcard certificates, and sites Ossiframe did not create.

## Live check to run before this is called verified

On a disposable Ubuntu 24.04 server with a domain you own that points at it, ports 80 and 443 open in the provider's console, and a deployed static site:

1. On the application's Settings tab, enter an email and review the HTTPS plan. Note whether Certbot is in it.
2. Approve. Record each step's result and the final checks.
3. Open `https://<domain>/` in a browser and confirm the padlock and the redirect from `http://`.
4. Read the certificate end date in the app. Run `sudo certbot renew --dry-run` on the server.
5. Redeploy the application and confirm the site and its release check still pass over HTTPS.
6. Disable HTTPS, confirm HTTP, then enable it again. Remove the application and confirm the certificate is gone.
7. Try a bad case: a domain that does not point at the server (the plan must stop at the preflight).
