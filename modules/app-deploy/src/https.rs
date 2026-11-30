//! HTTPS for an application (S18): a Let's Encrypt certificate from Certbot,
//! the TLS server block and the redirect from HTTP.
//!
//! Enable plan, in order:
//! 1. verify the app user (the plan's identity step, as for remove);
//! 2. `https-preflight` (gate, read-only): the site file carries this app's
//!    marker, `nginx -t` passes, the domain resolves to this server, and an
//!    active `ufw` allows ports 80 and 443;
//! 3. install Certbot from the Ubuntu archive, only when it is missing;
//! 4. create the challenge web root;
//! 5. `https-challenge-apply` (gate): the HTTP site plus the challenge
//!    location, with backup, `nginx -t`, reload and restore;
//! 6. `https-issue`: `certbot certonly --webroot` (HTTP-01, no DNS access);
//! 7. `https-tls-apply` (gate): the TLS site and the redirect, same safety.
//!
//! Ossiframe writes the site file itself. Certbot only issues and renews, so
//! edit, redeploy and remove keep working. Renewal is Certbot's systemd timer
//! with a deploy hook that reloads NGINX. The private key is never read.
//!
//! Disable writes the HTTP-only site back and keeps the certificate. Removing
//! an application that has HTTPS also deletes its certificate.

use crate::app_type::AppType;
use crate::create::{
    ACME_WEBROOT, CreateInput, STEP_USER_VERIFY, SiteMode, apply_site, find, nginx_marker,
    plan_slug, render_site, render_site_mode, run, run_ok, v,
};
use crate::identity::{app_slug, app_user};
use crate::paths::{AppRoot, EntryFile, ManagedPath, NGINX_SITES_AVAILABLE};
use crate::write::{self, FileMode};
use ossiframe_core::{
    AppSlug, CancelToken, CheckResult, CheckStatus, CommandSpec, DomainName, Executor, FileChange,
    Plan, PlanStep, ServiceEffect, StepMode, ValidationError,
};
use std::time::Duration;

pub const STEP_PREFLIGHT: &str = "https-preflight";
pub const STEP_CERTBOT_UPDATE: &str = "https-certbot-update";
pub const STEP_CERTBOT_INSTALL: &str = "https-certbot-install";
pub const STEP_WEBROOT: &str = "https-webroot";
pub const STEP_CHALLENGE_APPLY: &str = "https-challenge-apply";
pub const STEP_ISSUE: &str = "https-issue";
pub const STEP_TLS_APPLY: &str = "https-tls-apply";
pub const STEP_DISABLE_APPLY: &str = "https-disable-apply";
pub const STEP_CERT_DELETE: &str = "https-cert-delete";

const SHORT: Duration = Duration::from_secs(60);
const APPLY_DEADLINE: Duration = Duration::from_secs(300);
const INSTALL_DEADLINE: Duration = Duration::from_secs(20 * 60);
const ISSUE_DEADLINE: Duration = Duration::from_secs(10 * 60);
const CERTBOT: &str = "/usr/bin/certbot";
const APT_GET: &str = "/usr/bin/apt-get";
const ENV: &str = "/usr/bin/env";
const NGINX: &str = "/usr/sbin/nginx";
const UFW: &str = "/usr/sbin/ufw";
const OPENSSL: &str = "/usr/bin/openssl";
const CURL: &str = "/usr/bin/curl";
const GETENT: &str = "/usr/bin/getent";
const HEAD: &str = "/usr/bin/head";
const TEST: &str = "/usr/bin/test";
const GREP: &str = "/usr/bin/grep";
const SYSTEMCTL: &str = "/usr/bin/systemctl";
const INSTALL: &str = "/usr/bin/install";
const APP_HEADER: &str = "X-Ossiframe-App";
/// The only package Certbot needs here: the webroot method needs no plugin.
pub const CERTBOT_PACKAGE: &str = "certbot";

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

/// The contact address Let's Encrypt keeps for expiry notices. Letters,
/// digits and `._+-` in the local part (not starting with `-` or `.`), and a
/// domain name after `@`. Passed as one argument, never through a shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactEmail(String);

impl ContactEmail {
    pub fn parse(input: &str) -> Result<Self, ValidationError> {
        const F: &str = "email";
        let input = input.trim();
        let Some((local, domain)) = input.split_once('@') else {
            return Err(ValidationError::new(F, "must be an email address"));
        };
        let local_ok = !local.is_empty()
            && local.len() <= 64
            && local
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphanumeric())
            && local
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b));
        if input.len() > 254 || !local_ok || DomainName::parse(domain).is_err() {
            return Err(ValidationError::new(F, "must be an email address"));
        }
        Ok(Self(input.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What renders an application's site file.
#[derive(Debug, Clone)]
pub struct SiteInput {
    pub app_type: AppType,
    pub slug: AppSlug,
    pub domain: DomainName,
    pub entry_file: EntryFile,
}

impl SiteInput {
    fn create_input(&self) -> CreateInput {
        CreateInput {
            app_type: self.app_type,
            slug: self.slug.clone(),
            domain: self.domain.clone(),
            entry_file: self.entry_file.clone(),
            with_database: false,
            disable_default_site: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HttpsInput {
    pub app_type: AppType,
    pub slug: AppSlug,
    pub domain: DomainName,
    pub entry_file: EntryFile,
    pub email: ContactEmail,
    /// Send `Strict-Transport-Security`. Hard to undo, so opt-in.
    pub hsts: bool,
    /// Certbot is already installed: no install step.
    pub certbot_installed: bool,
}

impl HttpsInput {
    fn site_input(&self) -> CreateInput {
        CreateInput {
            app_type: self.app_type,
            slug: self.slug.clone(),
            domain: self.domain.clone(),
            entry_file: self.entry_file.clone(),
            with_database: false,
            disable_default_site: false,
        }
    }
}

/// What an HTTPS plan adds to a `Plan`.
#[derive(Debug, Clone)]
pub struct HttpsSteps {
    pub steps: Vec<PlanStep>,
    pub files: Vec<FileChange>,
    pub services: Vec<ServiceEffect>,
    /// Packages the plan installs, for the review.
    pub packages: Vec<String>,
}

fn st(id: &str, title: &str, command: CommandSpec, mode: StepMode, d: Duration) -> PlanStep {
    PlanStep {
        id: id.to_owned(),
        title: title.to_owned(),
        command,
        mode,
        deadline: d,
        requires_stdin: false,
    }
}

fn identity_step(slug: &AppSlug) -> Result<PlanStep, ValidationError> {
    let user = app_user(slug)?;
    Ok(st(
        STEP_USER_VERIFY,
        &format!("Verify {} is a safe application user", user.as_str()),
        CommandSpec::new(GETENT, &["passwd", "--", user.as_str()], SHORT)?,
        StepMode::Gate,
        SHORT,
    ))
}

fn site_path(slug: &AppSlug) -> Result<ManagedPath, ValidationError> {
    ManagedPath::parse(&format!("{NGINX_SITES_AVAILABLE}{}", slug.as_str()))
}

fn site_step(
    id: &str,
    title: &str,
    slug: &AppSlug,
    content: String,
) -> Result<PlanStep, ValidationError> {
    let mut step = st(
        id,
        title,
        write::root_write(
            "site",
            &site_path(slug)?,
            FileMode::M0644,
            content.into_bytes(),
        )?
        .remove(0)
        .command,
        StepMode::Gate,
        APPLY_DEADLINE,
    );
    step.requires_stdin = true;
    Ok(step)
}

fn nginx_reload() -> ServiceEffect {
    ServiceEffect {
        unit: "nginx".to_owned(),
        effect: "reload".to_owned(),
    }
}

pub fn enable_steps(input: &HttpsInput) -> Result<HttpsSteps, ValidationError> {
    let slug = app_slug(input.slug.as_str())?;
    let root = AppRoot::new(&slug)?;
    let site_input = input.site_input();
    let domain = input.domain.as_str();
    let mut steps = vec![
        identity_step(&slug)?,
        st(
            STEP_PREFLIGHT,
            "Check the site, NGINX, the domain's address and the firewall (read-only)",
            CommandSpec::new(HEAD, &["-n", "1", "--", site_path(&slug)?.as_str()], SHORT)?,
            StepMode::Gate,
            SHORT,
        ),
    ];
    let mut packages = Vec::new();
    if !input.certbot_installed {
        packages.push(CERTBOT_PACKAGE.to_owned());
        steps.push(st(
            STEP_CERTBOT_UPDATE,
            "Update the package lists",
            CommandSpec::privileged(APT_GET, &["update"], INSTALL_DEADLINE)?,
            StepMode::Durable,
            INSTALL_DEADLINE,
        ));
        steps.push(st(
            STEP_CERTBOT_INSTALL,
            "Install Certbot from the Ubuntu archive",
            CommandSpec::privileged(
                ENV,
                &[
                    "DEBIAN_FRONTEND=noninteractive",
                    "NEEDRESTART_SUSPEND=1",
                    APT_GET,
                    "install",
                    "-y",
                    "--no-install-recommends",
                    "-o",
                    "DPkg::Lock::Timeout=300",
                    CERTBOT_PACKAGE,
                ],
                INSTALL_DEADLINE,
            )?,
            StepMode::Durable,
            INSTALL_DEADLINE,
        ));
    }
    steps.push(st(
        STEP_WEBROOT,
        "Create the folder that answers the certificate challenge",
        CommandSpec::privileged(
            INSTALL,
            &[
                "-d",
                "-m",
                "0755",
                "-o",
                "root",
                "-g",
                "root",
                "--",
                ACME_WEBROOT,
            ],
            SHORT,
        )?,
        StepMode::Foreground,
        SHORT,
    ));
    steps.push(site_step(
        STEP_CHALLENGE_APPLY,
        "Add the challenge location to the NGINX site, test and reload (restored on failure)",
        &slug,
        render_site_mode(&site_input, &root, SiteMode::Challenge),
    )?);
    steps.push(st(
        STEP_ISSUE,
        &format!("Request a certificate for {domain} from Let's Encrypt"),
        CommandSpec::privileged(
            CERTBOT,
            &[
                "certonly",
                "--non-interactive",
                "--agree-tos",
                "--no-eff-email",
                "-m",
                input.email.as_str(),
                "--webroot",
                "-w",
                ACME_WEBROOT,
                "--cert-name",
                domain,
                "-d",
                domain,
                "--deploy-hook",
                "/usr/bin/systemctl reload nginx",
            ],
            ISSUE_DEADLINE,
        )?,
        StepMode::Durable,
        ISSUE_DEADLINE,
    ));
    steps.push(site_step(
        STEP_TLS_APPLY,
        "Write the HTTPS site and the redirect, test and reload (restored on failure)",
        &slug,
        render_site_mode(&site_input, &root, SiteMode::Tls { hsts: input.hsts }),
    )?);

    let site = site_path(&slug)?;
    let mut files = vec![
        FileChange {
            path: site.as_str().to_owned(),
            description: if input.hsts {
                "NGINX site rewritten: HTTP redirects to HTTPS, with Strict-Transport-Security"
            } else {
                "NGINX site rewritten: HTTP redirects to HTTPS"
            }
            .to_owned(),
        },
        FileChange {
            path: ACME_WEBROOT.to_owned(),
            description: "Folder for the certificate challenge, root, mode 0755".to_owned(),
        },
        FileChange {
            path: format!("/etc/letsencrypt/live/{domain}/"),
            description:
                "Certificate and private key, created by Certbot. Ossiframe never reads the key"
                    .to_owned(),
        },
    ];
    if !input.certbot_installed {
        files.push(FileChange {
            path: "/etc/letsencrypt/".to_owned(),
            description: "Certbot configuration, created by the package".to_owned(),
        });
    }
    let mut services = vec![nginx_reload()];
    services.push(ServiceEffect {
        unit: "certbot.timer".to_owned(),
        effect: "renews the certificate before it expires".to_owned(),
    });
    Ok(HttpsSteps {
        steps,
        files,
        services,
        packages,
    })
}

/// Writes the HTTP-only site back. The certificate stays on the server.
pub fn disable_steps(site: &SiteInput) -> Result<HttpsSteps, ValidationError> {
    let slug = app_slug(site.slug.as_str())?;
    let root = AppRoot::new(&slug)?;
    let site_input = site.create_input();
    let site = site_path(&slug)?;
    Ok(HttpsSteps {
        steps: vec![
            identity_step(&slug)?,
            site_step(
                STEP_DISABLE_APPLY,
                "Write the HTTP-only NGINX site, test and reload (restored on failure)",
                &slug,
                render_site(&site_input, &root),
            )?,
        ],
        files: vec![FileChange {
            path: site.as_str().to_owned(),
            description: "NGINX site rewritten as HTTP only. The certificate is kept".to_owned(),
        }],
        services: vec![nginx_reload()],
        packages: Vec::new(),
    })
}

/// The step that deletes an application's certificate when it is removed.
pub fn cert_delete_step(domain: &DomainName) -> Result<(PlanStep, FileChange), ValidationError> {
    let d = domain.as_str();
    Ok((
        st(
            STEP_CERT_DELETE,
            &format!("Delete the certificate for {d}"),
            CommandSpec::privileged(
                CERTBOT,
                &["delete", "--non-interactive", "--cert-name", d],
                SHORT,
            )?,
            StepMode::Gate,
            SHORT,
        ),
        FileChange {
            path: format!("/etc/letsencrypt/live/{d}/"),
            description: "Certificate and key deleted by Certbot".to_owned(),
        },
    ))
}

// ---------------------------------------------------------------------------
// Gates
// ---------------------------------------------------------------------------

pub fn is_gate(step_id: &str) -> bool {
    matches!(
        step_id,
        STEP_PREFLIGHT
            | STEP_CHALLENGE_APPLY
            | STEP_TLS_APPLY
            | STEP_DISABLE_APPLY
            | STEP_CERT_DELETE
    )
}

fn priv_cmd(program: &str, args: &[&str]) -> Result<CommandSpec, String> {
    v(CommandSpec::privileged(program, args, SHORT))
}

fn user_cmd(program: &str, args: &[&str]) -> Result<CommandSpec, String> {
    v(CommandSpec::new(program, args, SHORT))
}

/// Addresses in `getent ahostsv4` output: the first column, unique.
pub fn parse_addresses(stdout: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in stdout.lines() {
        if let Some(a) = line.split_whitespace().next()
            && a.parse::<std::net::Ipv4Addr>().is_ok()
            && !out.iter().any(|x| x == a)
        {
            out.push(a.to_owned());
        }
    }
    out
}

/// `Some(reason)` when an active `ufw` does not allow ports 80 and 443.
pub fn ufw_blocks(stdout: &str) -> Option<String> {
    if !stdout.trim_start().starts_with("Status: active") {
        return None;
    }
    let allows = |port: &str, profiles: &[&str]| {
        stdout.lines().any(|l| {
            let l = l.trim();
            l.contains("ALLOW")
                && (l
                    .split_whitespace()
                    .next()
                    .is_some_and(|rule| rule.split('/').next() == Some(port))
                    || profiles.iter().any(|p| l.starts_with(p)))
        })
    };
    let http = allows("80", &["Nginx HTTP", "Nginx Full"]);
    let https = allows("443", &["Nginx HTTPS", "Nginx Full"]);
    match (http, https) {
        (true, true) => None,
        (false, true) => Some("the server firewall (ufw) does not allow port 80".to_owned()),
        (true, false) => Some("the server firewall (ufw) does not allow port 443".to_owned()),
        (false, false) => {
            Some("the server firewall (ufw) does not allow ports 80 and 443".to_owned())
        }
    }
}

/// Delegation target of `create::run_gate` for the HTTPS gates.
pub async fn run_gate(
    exec: &dyn Executor,
    cancel: &CancelToken,
    plan: &Plan,
    step_id: &str,
) -> Result<String, String> {
    let slug = plan_slug(plan)?;
    match step_id {
        STEP_PREFLIGHT => preflight_gate(exec, cancel, plan, &slug).await,
        STEP_CHALLENGE_APPLY | STEP_TLS_APPLY | STEP_DISABLE_APPLY => {
            apply_site(exec, plan, step_id, false).await
        }
        STEP_CERT_DELETE => {
            let step = find(plan, STEP_CERT_DELETE)?;
            if step.command.program() != CERTBOT {
                return Err("the step is not valid; re-plan required".to_owned());
            }
            // A certificate that cannot be deleted is not worth failing a
            // removal that already succeeded; say so instead.
            match run(exec, cancel, &step.command).await? {
                (0, _) => Ok("the certificate was deleted".to_owned()),
                (c, _) => Ok(format!(
                    "the certificate could not be deleted (exit {c}); delete it on the server with certbot if you want it gone"
                )),
            }
        }
        other => Err(format!("unknown check {other}")),
    }
}

async fn preflight_gate(
    exec: &dyn Executor,
    cancel: &CancelToken,
    plan: &Plan,
    slug: &AppSlug,
) -> Result<String, String> {
    let marker = nginx_marker(slug);
    let site = site_path(slug).map_err(|e| e.to_string())?;
    let domain = {
        let tls = find(plan, STEP_ISSUE)?;
        tls.command
            .args()
            .iter()
            .position(|a| a == "-d")
            .and_then(|i| tls.command.args().get(i + 1))
            .cloned()
            .ok_or("the plan has no domain")?
    };
    DomainName::parse(&domain).map_err(|e| e.to_string())?;

    let head = user_cmd(HEAD, &["-n", "1", "--", site.as_str()])?;
    let r = run_ok(exec, cancel, &head, "reading the site file").await?;
    if r.stdout.lines().next() != Some(marker.as_str()) {
        return Err(format!(
            "{} is missing or does not carry this application's Ossiframe marker; HTTPS is not set up on a site that was edited by hand",
            site.as_str()
        ));
    }
    let nginx = priv_cmd(NGINX, &["-t"])?;
    let (code, r) = run(exec, cancel, &nginx).await?;
    if code != 0 {
        return Err(format!(
            "nginx -t fails before any change (exit {code}): {}",
            r.stderr
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_control())
                .take(160)
                .collect::<String>()
        ));
    }
    let mut notes: Vec<String> = Vec::new();

    let resolved = {
        let cmd = user_cmd(GETENT, &["ahostsv4", "--", &domain])?;
        let (code, r) = run(exec, cancel, &cmd).await?;
        if code != 0 {
            return Err(format!(
                "{domain} does not resolve to an address; point its DNS record at this server first"
            ));
        }
        parse_addresses(&r.stdout)
    };
    if resolved.is_empty() {
        return Err(format!("{domain} does not resolve to an IPv4 address"));
    }
    let host = plan.target.host.as_str();
    let expected: Vec<String> = if host.parse::<std::net::Ipv4Addr>().is_ok() {
        vec![host.to_owned()]
    } else {
        let cmd = user_cmd(GETENT, &["ahostsv4", "--", host])?;
        match run(exec, cancel, &cmd).await {
            Ok((0, r)) => parse_addresses(&r.stdout),
            _ => Vec::new(),
        }
    };
    if expected.is_empty() {
        notes.push(
            "the server's own address could not be compared with the domain; the certificate request will tell"
                .to_owned(),
        );
    } else if !resolved.iter().any(|a| expected.contains(a)) {
        return Err(format!(
            "{domain} resolves to {}, but this server is {}. Point the domain at this server first",
            resolved.join(", "),
            expected.join(", ")
        ));
    }

    if let Ok(ufw) = priv_cmd(UFW, &["status"])
        && let Ok((0, r)) = run(exec, cancel, &ufw).await
        && let Some(reason) = ufw_blocks(&r.stdout)
    {
        return Err(reason);
    }
    notes.push(
        "a firewall in your hosting provider's console cannot be checked from here: ports 80 and 443 must be open there"
            .to_owned(),
    );
    Ok(format!(
        "the site is Ossiframe's, nginx -t passes, {domain} resolves to {}. {}",
        resolved.join(", "),
        notes.join(". ")
    ))
}

// ---------------------------------------------------------------------------
// Verification
// ---------------------------------------------------------------------------

fn check(
    id: &str,
    title: &str,
    essential: bool,
    ok: bool,
    detail: impl Into<String>,
) -> CheckResult {
    CheckResult {
        component: "app".to_owned(),
        id: id.to_owned(),
        title: title.to_owned(),
        essential,
        status: if ok {
            CheckStatus::Pass
        } else {
            CheckStatus::Fail
        },
        detail: detail.into(),
    }
}

/// Status line and header facts of the last response in `curl -D -` output.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub app: Option<String>,
    pub location: Option<String>,
}

pub fn parse_answer(stdout: &str) -> Option<Answer> {
    let block = stdout
        .split("\r\n\r\n")
        .flat_map(|b| b.split("\n\n"))
        .filter(|b| b.trim_start().starts_with("HTTP/"))
        .last()?;
    let mut lines = block.trim_start().lines();
    let status = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let mut app = None;
    let mut location = None;
    for l in lines {
        if let Some((k, val)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case(APP_HEADER) {
                app = Some(val.trim().to_owned());
            } else if k.trim().eq_ignore_ascii_case("location") {
                location = Some(val.trim().to_owned());
            }
        }
    }
    Some(Answer {
        status,
        app,
        location,
    })
}

fn probe(args: &[&str]) -> Result<CommandSpec, String> {
    let mut all = vec!["-sS", "-o", "/dev/null", "-D", "-", "--max-time", "10"];
    all.extend_from_slice(args);
    user_cmd(CURL, &all)
}

/// `https://<domain>/` answers from this server with a certificate that
/// verifies for the name, and `http://` redirects to it.
pub async fn verify_enabled(
    exec: &dyn Executor,
    cancel: &CancelToken,
    slug: &AppSlug,
    domain: &DomainName,
) -> Vec<CheckResult> {
    let d = domain.as_str();
    let mut out = Vec::new();

    let https = probe(&[
        "--resolve",
        &format!("{d}:443:127.0.0.1"),
        &format!("https://{d}/"),
    ]);
    out.push(match https {
        Err(e) => check(
            "https",
            "HTTPS answers with a valid certificate",
            true,
            false,
            e,
        ),
        Ok(cmd) => match run(exec, cancel, &cmd).await {
            Ok((0, r)) => match parse_answer(&r.stdout) {
                Some(a) if a.app.as_deref() == Some(slug.as_str()) => check(
                    "https",
                    "HTTPS answers with a valid certificate",
                    true,
                    true,
                    format!(
                        "https://{d}/ answered {} with a certificate that verifies for the name",
                        a.status
                    ),
                ),
                _ => check(
                    "https",
                    "HTTPS answers with a valid certificate",
                    true,
                    false,
                    "the HTTPS answer did not come from this application's site",
                ),
            },
            Ok((60 | 51, _)) => check(
                "https",
                "HTTPS answers with a valid certificate",
                true,
                false,
                "the certificate does not verify for the domain",
            ),
            Ok((c, _)) => check(
                "https",
                "HTTPS answers with a valid certificate",
                true,
                false,
                format!("curl could not get an HTTPS answer (exit {c})"),
            ),
            Err(e) => check(
                "https",
                "HTTPS answers with a valid certificate",
                true,
                false,
                e,
            ),
        },
    });

    let host = format!("Host: {d}");
    let redirect = probe(&["-H", &host, "http://127.0.0.1/"]);
    out.push(match redirect {
        Err(e) => check("redirect", "HTTP redirects to HTTPS", true, false, e),
        Ok(cmd) => match run(exec, cancel, &cmd).await {
            Ok((0, r)) => match parse_answer(&r.stdout) {
                Some(a)
                    if (a.status == 301 || a.status == 308)
                        && a.location
                            .as_deref()
                            .is_some_and(|l| l.starts_with(&format!("https://{d}/"))) =>
                {
                    check(
                        "redirect",
                        "HTTP redirects to HTTPS",
                        true,
                        true,
                        format!("http://{d}/ answers {} to https://{d}/", a.status),
                    )
                }
                Some(a) => check(
                    "redirect",
                    "HTTP redirects to HTTPS",
                    true,
                    false,
                    format!(
                        "http://{d}/ answered {} without a redirect to HTTPS",
                        a.status
                    ),
                ),
                None => check(
                    "redirect",
                    "HTTP redirects to HTTPS",
                    true,
                    false,
                    "no HTTP answer",
                ),
            },
            Ok((c, _)) => check(
                "redirect",
                "HTTP redirects to HTTPS",
                true,
                false,
                format!("curl could not get an answer (exit {c})"),
            ),
            Err(e) => check("redirect", "HTTP redirects to HTTPS", true, false, e),
        },
    });

    // Renewal is not essential to the site working today, so a failure is a
    // visible warning, not a failed operation.
    let timer = priv_cmd(SYSTEMCTL, &["is-enabled", "certbot.timer"]);
    out.push(match timer {
        Ok(cmd) => {
            let ok = matches!(run(exec, cancel, &cmd).await, Ok((0, _)));
            check(
                "renewal-timer",
                "Certbot's renewal timer is enabled",
                false,
                ok,
                if ok {
                    "certbot.timer is enabled".to_owned()
                } else {
                    "certbot.timer is not enabled, so the certificate will not renew by itself"
                        .to_owned()
                },
            )
        }
        Err(e) => check(
            "renewal-timer",
            "Certbot's renewal timer is enabled",
            false,
            false,
            e,
        ),
    });
    let dry = CommandSpec::privileged(
        CERTBOT,
        &["renew", "--dry-run", "--cert-name", d],
        ISSUE_DEADLINE,
    )
    .map_err(|e| e.to_string());
    out.push(match dry {
        Ok(cmd) => {
            let ok = matches!(run(exec, cancel, &cmd).await, Ok((0, _)));
            check(
                "renewal-dry-run",
                "A renewal test succeeds",
                false,
                ok,
                if ok {
                    "certbot renew --dry-run succeeded".to_owned()
                } else {
                    "certbot renew --dry-run failed: the certificate is valid now but may not renew. Run it on the server to see why".to_owned()
                },
            )
        }
        Err(e) => check("renewal-dry-run", "A renewal test succeeds", false, false, e),
    });
    out
}

/// After disabling: the site file is HTTP only and the app still answers.
pub async fn verify_disabled(
    exec: &dyn Executor,
    cancel: &CancelToken,
    slug: &AppSlug,
    domain: &DomainName,
) -> Vec<CheckResult> {
    let mut out = Vec::new();
    let path = site_path(slug)
        .map(|p| p.as_str().to_owned())
        .map_err(|e| e.to_string());
    out.push(
        match path.and_then(|p| user_cmd(GREP, &["-q", "--", "listen 443", &p])) {
            Ok(cmd) => match run(exec, cancel, &cmd).await {
                Ok((1, _)) => check(
                    "http-only",
                    "The site is HTTP only",
                    true,
                    true,
                    "the site file has no port 443 server",
                ),
                Ok((0, _)) => check(
                    "http-only",
                    "The site is HTTP only",
                    true,
                    false,
                    "the site file still has a port 443 server",
                ),
                Ok((c, _)) => check(
                    "http-only",
                    "The site is HTTP only",
                    true,
                    false,
                    format!("the site file could not be checked (exit {c})"),
                ),
                Err(e) => check("http-only", "The site is HTTP only", true, false, e),
            },
            Err(e) => check("http-only", "The site is HTTP only", true, false, e),
        },
    );
    let host = format!("Host: {}", domain.as_str());
    out.push(match probe(&["-H", &host, "http://127.0.0.1/"]) {
        Ok(cmd) => match run(exec, cancel, &cmd).await {
            Ok((0, r)) => {
                let ok = parse_answer(&r.stdout).is_some_and(|a| {
                    a.app.as_deref() == Some(slug.as_str()) && a.location.is_none()
                });
                check(
                    "http",
                    "HTTP answers without a redirect",
                    true,
                    ok,
                    if ok {
                        "the site answers on port 80 without a redirect"
                    } else {
                        "port 80 did not answer from this application's site, or still redirects"
                    },
                )
            }
            Ok((c, _)) => check(
                "http",
                "HTTP answers without a redirect",
                true,
                false,
                format!("curl could not get an answer (exit {c})"),
            ),
            Err(e) => check("http", "HTTP answers without a redirect", true, false, e),
        },
        Err(e) => check("http", "HTTP answers without a redirect", true, false, e),
    });
    out
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

/// The command that reads a certificate's end date. Read as root because the
/// certificate directory is not readable by the SSH user. Only the date is
/// printed: `-noout -enddate`.
pub fn expiry_command(domain: &DomainName) -> Result<CommandSpec, ValidationError> {
    let path = format!("/etc/letsencrypt/live/{}/fullchain.pem", domain.as_str());
    CommandSpec::privileged(
        OPENSSL,
        &["x509", "-noout", "-enddate", "-in", &path],
        SHORT,
    )
}

/// `notAfter=Feb  1 12:00:00 2027 GMT` as `2027-02-01`.
pub fn parse_not_after(stdout: &str) -> Option<String> {
    let rest = stdout
        .lines()
        .find_map(|l| l.trim().strip_prefix("notAfter="))?;
    let mut it = rest.split_whitespace();
    let month = it.next()?;
    let day: u32 = it.next()?.parse().ok()?;
    let _time = it.next()?;
    let year: u32 = it.next()?.parse().ok()?;
    let m = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|x| *x == month)?
        + 1;
    if !(1..=31).contains(&day) || !(2000..=2999).contains(&year) {
        return None;
    }
    Some(format!("{year:04}-{m:02}-{day:02}"))
}

/// Whether Certbot is installed: `test -x /usr/bin/certbot`.
pub fn certbot_probe() -> Result<CommandSpec, ValidationError> {
    CommandSpec::new(TEST, &["-x", CERTBOT], SHORT)
}

#[cfg(test)]
mod tests;
