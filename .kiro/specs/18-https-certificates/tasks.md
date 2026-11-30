# Implementation Plan

Tasks 2 to 9 are implemented. Tasks 1 and 10 need a real server.

- [ ] 1. Check `certbot` and `python3-certbot-nginx` in the noble archive (component, version, dependencies) and record the result.
- [x] 2. Provisioning: add the optional `certbot` component, its plan text and verification (`certbot`, `certbot.timer`), with tests.
- [x] 3. Deploy: extend `render_site` with the TLS variant, keep the HTTP-only output byte identical, with tests.
- [x] 4. Deploy: preflight (DNS, firewall, nginx, site marker, Certbot, archive) with fake-output tests.
- [x] 5. Deploy: plan, steps, rollback and verification for `enable-https`, including the install-when-missing step, with engine tests.
- [x] 6. Desktop: commands, store fields (HTTPS state, expiry), capability and drift tests.
- [x] 7. UI: HTTPS section on the application detail page, plan review, result, expiry; light and dark; keyboard and error states.
- [x] 8. Interaction: edit, rebuild and remove keep or clean the TLS block; disable-HTTPS operation.
- [x] 9. Docs: deploy, security, compatibility, known limitations, roadmap, changelog; replace the "no HTTPS" notes.
- [ ] 10. Live check on a disposable server with a real domain; record in `docs/verification/s18-https-certificates.md`.
