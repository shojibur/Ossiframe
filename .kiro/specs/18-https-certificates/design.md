# Design Document

## Overview

HTTPS is one new Deploy operation, "enable-https", built on the same pieces as the existing create and remove operations: a plan, a gate, steps run as fixed commands, verification and rollback. Certbot is installed from the Ubuntu archive, either in provisioning or inside the plan when missing. Implemented; not verified on a real server (see the S18 verification record).

## Decisions

| Question | Decision | Reason |
|---|---|---|
| How to get certificates | Certbot from the Ubuntu 24.04 archive | Maintained, packaged, ships a renewal timer. No ACME client to write, no snap, no downloaded script. |
| Challenge | HTTP-01 | Needs no DNS provider credentials. Wildcards are out of scope. |
| Who writes the site file | Ossiframe, from one template | Certbot's own edits would drift from the template and break edit and remove. Certbot only issues: `certonly --webroot`, no installer and no NGINX plugin. |
| Where Certbot comes from | Optional provisioning component, plus an install step in the HTTPS plan when missing | The user can prepare a server once, and an HTTPS plan on a server provisioned earlier still works. Same packages and the same verification in both places. |
| Renewal | Certbot's `certbot.timer` and a deploy hook that reloads nginx | The system already handles it. Ossiframe verifies it and does not run its own scheduler. |
| HSTS | Off by default, a checkbox in the plan | Hard to undo. |
| Wildcard DNS names such as `sslip.io` | Warn | Shared domains may be rate-limited by the certificate authority. |

## Components

- `modules/ubuntu-provisioning/src/components.rs`: a `certbot` component (`packages: ["certbot"]`, `requires: ["nginx"]`, no unit listed, `optional: true`, not in `DEFAULT_SELECTION`). The webroot method needs no plugin. Package names and archive component are assumptions until checked against the noble archive, as for the other components.
- `modules/app-deploy`: a new `https` module next to `create.rs`:
  - `render_site(input, root, tls: Option<&TlsPaths>)` extends the existing template. Without TLS the output stays byte for byte as today (a test asserts it). With TLS it adds a port 80 block that serves `/.well-known/acme-challenge/` and redirects everything else, and a port 443 block with `ssl_certificate` and `ssl_certificate_key` at the Certbot paths for the domain and the protocol and session settings written in the file (Certbot's own options file is not created by `certonly`).
  - `plan_enable_https(...)`, preflight, steps and verification, using the shared engine.
- `crates/ossiframe-desktop`: commands `https_plan` and `https_run`, store fields for HTTPS state and expiry on an application, and an expiry read command. All typed. None returns key or certificate contents.
- UI: an "HTTPS" section on the application detail page with the plan review (domain, email, agreement, HSTS option, packages, files, authority), progress, result and expiry. Shared plan and progress components are reused.

## Steps of the operation

0. Verify the app user.
1. Preflight (read-only): DNS resolution of the domain against the server's address, firewall state, nginx active and `nginx -t`, site file recognised by Ossiframe's marker, Certbot present and version, archive availability if it is not.
2. Install Certbot (only if missing, from the archive).
3. Create the challenge folder and write the HTTP site with the challenge location (backup, `nginx -t`, reload, restore on failure).
4. Issue the certificate (`certonly --webroot`, HTTP-01, non-interactive, email and agreement from the plan). Output is captured, redacted and bounded.
5. Write the TLS site file the same way (temporary name, `nginx -t`, move, reload; on failure restore the previous file).
6. Verify: `https://<domain>/` answers locally with the certificate for that name, `http://<domain>/` redirects, and `certbot renew --dry-run` succeeds. The first two decide success. The third decides "completed with a warning".
7. Record: HTTPS state in the store. The certificate's end date is read from the server on demand, not stored.

## Failure handling

- Certificate issued but nginx fails: the old site file is restored. The certificate stays on the server and the result says so.
- Issue fails (DNS, firewall, rate limit): nothing else changes. The message names the likely cause and shows the redacted Certbot message.
- The connection is lost after step 3 or 4: the operation ends as "outcome unknown", and the existing reconcile logic (read the site file and certificate state) decides. A half-written file is never left because the move is atomic.

## Security

- No secret is read or sent. The private key never leaves the server and is never read by Ossiframe.
- All remote commands are fixed argument lists with validated values (domain name, email, slug). The domain and email pass the existing identifier validation plus a stricter DNS and email grammar. No value is spliced into shell text.
- The only external service contacted is the certificate authority, by Certbot on the server. The plan names it. The desktop app contacts nothing new.
- The subscriber agreement is accepted by the user in the plan.

## Testing

- Template tests: HTTP-only output unchanged, TLS output, redirect keeps the challenge path, HSTS option.
- Plan and preflight tests with fake outputs for every outcome in Requirement 3 and 4.
- Engine tests for each failure in "Failure handling", including restoring the previous file.
- Provisioning tests: component resolution, plan and verification of `certbot`.
- Drift tests: Doctor registers no HTTPS command, and apps without application deployment generate none.
- A live check on a disposable server with a real domain, recorded in `docs/verification/s18-https-certificates.md`. Before then, the status is Implemented and Not verified.

## Out of scope

Wildcard and DNS-01 certificates, other certificate authorities, importing existing certificates, managing certificates for sites Ossiframe did not create, HTTP/2 and HTTP/3 tuning, and a Certbot snap install.
