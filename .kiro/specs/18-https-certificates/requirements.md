# Requirements Document

## Introduction

S18 adds HTTPS to the applications that Ossiframe Deploy creates. Today the generated NGINX site listens on port 80 only, so `https://` to an application fails even when port 443 is open. S18 adds an opt-in "Enable HTTPS" operation that obtains a Let's Encrypt certificate with Certbot, writes the TLS server block and an HTTP to HTTPS redirect, and verifies the result. It also makes Certbot available through provisioning, and through the HTTPS plan itself when it is missing. S18 is implemented and has not run on a real server.

## Requirements

### Requirement 1: Certbot as a provisioning component

1. Ubuntu provisioning SHALL offer an optional component `certbot` (package `certbot` from the Ubuntu 24.04 archive, no snap, no PPA, no downloaded script). It SHALL require `nginx` and SHALL NOT be in the default selection.
2. The component SHALL be planned, installed and verified like every other component: the plan lists the packages, versions and disk use, and the verification confirms the `certbot` command and the renewal timer unit (`certbot.timer`).
3. Package names and archive component SHALL be checked against the noble archive and recorded before release, as for the other components.

### Requirement 2: Enable HTTPS on an application

1. Deploy SHALL offer "Enable HTTPS" on an application that is deployed or created and whose domain is a DNS name. An IP address SHALL be refused.
2. The action SHALL produce a plan the user reviews and approves, like every other Deploy change. Nothing runs before approval. The plan SHALL show the domain, the contact email for Let's Encrypt, the packages to install (if any), the files to change and the certificate authority that will be contacted.
3. The contact email SHALL be entered by the user for each application or server, never inferred. It is stored as ordinary configuration, not as a secret.
4. The user SHALL accept the Let's Encrypt subscriber agreement in the plan. Ossiframe SHALL NOT accept it silently.
5. The action SHALL be refused, with a plain reason, when the domain is not a DNS name, when the application is not created, or when another operation is running on the server.

### Requirement 3: Preflight

1. Before the plan can be approved, preflight SHALL check, read-only: the domain resolves to the server's public address; ports 80 and 443 are not blocked on the server (the server firewall, if one is active, is read); nginx is installed, active and passes `nginx -t`; and the application's site file is the one Deploy created.
2. A cloud provider firewall is outside the server and cannot be read. The plan SHALL say so and SHALL tell the user to open ports 80 and 443 in the provider's console. Whether the challenge can be reached is decided by the HTTP-01 verification in the issue step.
3. If DNS does not resolve to the server, the plan SHALL be blocked with the observed and expected addresses.
4. Preflight SHALL warn that shared wildcard DNS names (for example `sslip.io`) may be refused or rate-limited by Let's Encrypt, and that a domain the user owns is the supported case.

### Requirement 4: Install Certbot when missing

1. If Certbot is not installed, the HTTPS plan SHALL include an install step for the packages of Requirement 1, from the Ubuntu archive only. The plan SHALL show it as a separate change from the HTTPS change.
2. If the archive packages are not available (for example no `universe` component or a failed `apt`), preflight SHALL block with the reason and SHALL NOT fall back to a snap, a downloaded script or another source.
3. If Certbot is installed, the step SHALL be omitted. An already installed Certbot SHALL NOT be reinstalled or upgraded by this operation.

### Requirement 5: Certificate and server configuration

1. The issue step SHALL use the HTTP-01 challenge through the webroot method, so it needs no DNS provider credentials and no Certbot NGINX plugin. Wildcard certificates are out of scope.
2. The step SHALL NOT let Certbot edit the site file freely. Ossiframe SHALL write the TLS server block, the redirect and the paths to the certificate and key itself, from one template, so that edit, rebuild and removal of an application keep working.
3. The TLS block SHALL name its protocols (TLS 1.2 and 1.3) and session settings itself, because `certonly` does not create Certbot's options file, and SHALL send `Strict-Transport-Security` only if the user selects it in the plan, because it is hard to undo.
4. The redirect from HTTP to HTTPS SHALL keep `/.well-known/acme-challenge/` reachable on port 80, so renewal works.
5. Every file change SHALL be validated with `nginx -t` before reload. If the test or the reload fails, the previous site file SHALL be restored and the operation SHALL fail without leaving a half-written configuration, as for creating an application.
6. Private keys SHALL stay on the server under Certbot's directories with Certbot's permissions. Ossiframe SHALL NOT read, copy, log or store the private key or the certificate contents.

### Requirement 6: Renewal

1. Renewal SHALL be performed by Certbot's systemd timer, not by Ossiframe. The operation SHALL verify that the timer is enabled and SHALL run `certbot renew --dry-run` once, and report the result.
2. A renewal hook SHALL reload nginx after renewal. A failing dry run SHALL make the operation end as "completed with a warning" and say what to fix, because the certificate is valid but will not renew.
3. The application detail page SHALL show the certificate's expiry date, read from the server on demand, and SHALL say when it cannot be read.

### Requirement 7: Verification and result

1. After the change, the operation SHALL verify from the server that `https://<domain>/` answers locally with the new certificate for that name, and that `http://<domain>/` redirects. A failed check SHALL be reported as such and SHALL NOT be shown as success.
2. The application SHALL record its HTTPS state (off, on, failed) and the certificate expiry in the local store. The URL shown for the application SHALL be `https://` only when the verification passed.
3. Operation history SHALL record the steps and results, without secrets and without certificate contents.

### Requirement 8: Interaction with other flows

1. Editing an application SHALL keep its TLS block. Removing an application SHALL remove its site file and, after a plan that says so, the certificate files created for it (`certbot delete`), and SHALL leave other applications untouched.
2. A rebuild or redeploy SHALL NOT overwrite the TLS block.
3. Disabling HTTPS SHALL be a separate planned operation that restores the HTTP-only site and does not delete the certificate unless the user selects that.

### Requirement 9: Boundaries

1. S18 SHALL add no new generic shell, no new dependency in the Rust or web code, and no command that returns a secret. Remote commands SHALL be fixed, parameterized and validated like the existing operations.
2. Doctor SHALL be unchanged. Apps generated without `--enable-app-deploy` SHALL be unchanged.
3. The generator SHALL NOT generate HTTPS commands for apps that do not enable application deployment.

### Requirement 10: Verification and documents

1. Unit tests SHALL cover the site template (HTTP-only and TLS), the plan, the preflight outcomes, and the rollback on a failed `nginx -t`.
2. A live check on a disposable Ubuntu 24.04 server with a domain the user owns SHALL be recorded before the feature is called verified. Until then it SHALL be "Implemented, not verified".
3. `docs/deploy.md`, `docs/security.md`, `docs/compatibility.md`, `docs/known-limitations.md`, the roadmap and the changelog SHALL be updated. Before S18 ships, the documents SHALL say that Deploy provides no HTTPS.
