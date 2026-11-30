use super::*;
use async_trait::async_trait;
use ossiframe_core::{
    ExecError, ExecResult, ExitStatus, PlanTarget, Preconditions, Resources, SudoMode,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

type Resp = Box<dyn Fn(&CommandSpec) -> (i32, String) + Send + Sync>;

struct Fake {
    log: Mutex<Vec<String>>,
    resp: Resp,
}

impl Fake {
    fn new(resp: impl Fn(&CommandSpec) -> (i32, String) + Send + Sync + 'static) -> Self {
        Self {
            log: Mutex::default(),
            resp: Box::new(resp),
        }
    }
}

#[async_trait]
impl Executor for Fake {
    async fn run(&self, s: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
        self.log.lock().unwrap().push(s.to_command_line());
        let (code, out) = (self.resp)(s);
        Ok(ExecResult {
            exit: ExitStatus::Code(code),
            stdout: out,
            stderr: String::new(),
            truncated: false,
        })
    }
}

fn input(t: AppType, certbot_installed: bool, hsts: bool) -> HttpsInput {
    HttpsInput {
        app_type: t,
        slug: app_slug("blog").unwrap(),
        domain: DomainName::parse("blog.example.com").unwrap(),
        entry_file: EntryFile::parse(if t == AppType::Laravel {
            "public/index.php"
        } else {
            "index.html"
        })
        .unwrap(),
        email: ContactEmail::parse("owner@example.com").unwrap(),
        hsts,
        certbot_installed,
    }
}

fn ids(steps: &HttpsSteps) -> Vec<&str> {
    steps.steps.iter().map(|s| s.id.as_str()).collect()
}

fn plan_of(i: &HttpsInput, host: &str) -> Plan {
    Plan {
        target: PlanTarget {
            server_id: "s".into(),
            name: "n".into(),
            host: host.into(),
            port: 22,
            user: "u".into(),
            host_key_sha256: "k".into(),
            app_id: Some("a".into()),
        },
        os: "ubuntu 24.04".into(),
        components: vec![],
        already_present: vec![],
        packages: vec![],
        files: vec![],
        services: vec![],
        resources: Resources {
            disk_mb_needed: 1,
            mem_mb_min: 1,
        },
        privileges: vec![],
        limitations: vec![],
        steps: enable_steps(i).unwrap().steps,
        preconditions: Preconditions {
            os_version: "24.04".into(),
            packages: BTreeMap::new(),
            sudo: SudoMode::Passwordless,
            package_sources: vec![],
            watched_listings: BTreeMap::new(),
            min_mem_mb: 1,
            min_disk_mb: 1,
            server_managed: false,
        },
    }
}

#[test]
fn the_email_grammar_is_strict() {
    assert!(ContactEmail::parse("owner@example.com").is_ok());
    assert!(ContactEmail::parse("first.last+tag@mail.example.co").is_ok());
    for bad in [
        "",
        "owner",
        "@example.com",
        "-o@example.com",
        ".o@example.com",
        "o@localhost",
        "o@1.2.3.4",
        "o p@example.com",
        "o;id@example.com",
        "o@exa mple.com",
        "o@example.com\n-d evil.com",
        "a@b@example.com",
    ] {
        assert!(ContactEmail::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn the_enable_plan_installs_certbot_only_when_it_is_missing() {
    let missing = enable_steps(&input(AppType::Static, false, false)).unwrap();
    assert_eq!(
        ids(&missing),
        [
            "app-user-verify",
            "https-preflight",
            "https-certbot-update",
            "https-certbot-install",
            "https-webroot",
            "https-challenge-apply",
            "https-issue",
            "https-tls-apply"
        ]
    );
    assert_eq!(missing.packages, ["certbot"]);
    let present = enable_steps(&input(AppType::Static, true, false)).unwrap();
    assert_eq!(
        ids(&present),
        [
            "app-user-verify",
            "https-preflight",
            "https-webroot",
            "https-challenge-apply",
            "https-issue",
            "https-tls-apply"
        ]
    );
    assert!(present.packages.is_empty());
}

#[test]
fn the_install_step_is_a_fixed_archive_install_of_one_package() {
    let steps = enable_steps(&input(AppType::Static, false, false)).unwrap();
    let install = steps
        .steps
        .iter()
        .find(|s| s.id == STEP_CERTBOT_INSTALL)
        .unwrap();
    assert_eq!(install.mode, StepMode::Durable);
    let line = install.command.to_command_line();
    assert!(line.ends_with("'certbot'"), "{line}");
    assert!(line.contains("DEBIAN_FRONTEND=noninteractive"));
    for forbidden in ["snap", "curl", "pip", "add-apt-repository", "ppa"] {
        assert!(!line.contains(forbidden), "{line}");
    }
}

#[test]
fn the_issue_step_is_http_01_for_the_domain_only() {
    let steps = enable_steps(&input(AppType::Static, true, false)).unwrap();
    let issue = steps.steps.iter().find(|s| s.id == STEP_ISSUE).unwrap();
    let args = issue.command.args();
    assert_eq!(issue.command.program(), "/usr/bin/certbot");
    for a in ["certonly", "--non-interactive", "--agree-tos", "--webroot"] {
        assert!(args.iter().any(|x| x == a), "{a}");
    }
    assert!(
        !args
            .iter()
            .any(|a| a == "--manual" || a == "--dns-cloudflare")
    );
    let at = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    assert_eq!(at("-d"), Some("blog.example.com"));
    assert_eq!(at("-m"), Some("owner@example.com"));
    assert_eq!(at("--cert-name"), Some("blog.example.com"));
    assert_eq!(at("-w"), Some(ACME_WEBROOT));
    assert_eq!(at("--deploy-hook"), Some("/usr/bin/systemctl reload nginx"));
}

#[test]
fn the_tls_site_redirects_keeps_the_challenge_and_serves_the_app() {
    let i = input(AppType::Laravel, true, false);
    let steps = enable_steps(&i).unwrap();
    let tls = steps.steps.iter().find(|s| s.id == STEP_TLS_APPLY).unwrap();
    let text = String::from_utf8(tls.command.stdin().unwrap().to_vec()).unwrap();
    assert_eq!(
        text.lines().next(),
        Some(nginx_marker(&i.slug).as_str()),
        "the marker is the first line"
    );
    for want in [
        "listen 443 ssl;",
        "listen [::]:443 ssl;",
        "location ^~ /.well-known/acme-challenge/",
        "return 301 https://blog.example.com$request_uri;",
        "ssl_certificate /etc/letsencrypt/live/blog.example.com/fullchain.pem;",
        "ssl_certificate_key /etc/letsencrypt/live/blog.example.com/privkey.pem;",
        "ssl_protocols TLSv1.2 TLSv1.3;",
        "fastcgi_pass unix:/run/php/ossiframe-blog.sock;",
        "add_header X-Ossiframe-App blog always;",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    assert!(!text.contains("Strict-Transport-Security"));
    assert!(
        !text.contains("options-ssl-nginx"),
        "no file Certbot may not have written"
    );
}

#[test]
fn hsts_is_only_sent_when_chosen() {
    let with = enable_steps(&input(AppType::Static, true, true)).unwrap();
    let tls = with.steps.iter().find(|s| s.id == STEP_TLS_APPLY).unwrap();
    let text = String::from_utf8(tls.command.stdin().unwrap().to_vec()).unwrap();
    assert!(text.contains("Strict-Transport-Security"));
    assert!(
        with.files[0]
            .description
            .contains("Strict-Transport-Security")
    );
}

#[test]
fn the_http_only_site_is_unchanged_by_the_modes() {
    let i = input(AppType::Static, true, false);
    let c = i.site_input();
    let root = AppRoot::new(&i.slug).unwrap();
    let http = render_site(&c, &root);
    assert!(
        !http.contains("443") && !http.contains("acme-challenge") && !http.contains("return 301")
    );
    let challenge = render_site_mode(&c, &root, SiteMode::Challenge);
    assert!(challenge.contains("acme-challenge") && !challenge.contains("443"));
    // Challenge is the HTTP site plus one line.
    assert_eq!(challenge.lines().count(), http.lines().count() + 1);
    let disable = disable_steps(&SiteInput {
        app_type: i.app_type,
        slug: i.slug.clone(),
        domain: i.domain.clone(),
        entry_file: i.entry_file.clone(),
    })
    .unwrap();
    let back = disable
        .steps
        .iter()
        .find(|s| s.id == STEP_DISABLE_APPLY)
        .unwrap();
    assert_eq!(back.command.stdin().unwrap(), http.as_bytes());
}

#[test]
fn every_site_write_carries_its_content_and_is_a_gate() {
    for step in enable_steps(&input(AppType::Static, true, false))
        .unwrap()
        .steps
        .iter()
        .filter(|s| is_gate(&s.id) && s.id != STEP_PREFLIGHT)
    {
        assert_eq!(step.mode, StepMode::Gate, "{}", step.id);
        assert!(
            step.requires_stdin && step.command.has_stdin(),
            "{}",
            step.id
        );
    }
}

#[test]
fn the_plan_lists_the_files_and_services_it_changes() {
    let s = enable_steps(&input(AppType::Static, false, false)).unwrap();
    let paths: Vec<&str> = s.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"/etc/nginx/sites-available/ossiframe-blog"));
    assert!(paths.contains(&ACME_WEBROOT));
    assert!(paths.contains(&"/etc/letsencrypt/live/blog.example.com/"));
    assert!(s.services.iter().any(|x| x.unit == "nginx"));
    assert!(s.services.iter().any(|x| x.unit == "certbot.timer"));
}

#[test]
fn parse_addresses_keeps_ipv4_once() {
    let out = "203.0.113.7    STREAM blog.example.com\n203.0.113.7    DGRAM\n203.0.113.7    RAW\n";
    assert_eq!(parse_addresses(out), ["203.0.113.7"]);
    assert!(parse_addresses("").is_empty());
    assert!(parse_addresses("::1 STREAM x\n").is_empty());
}

#[test]
fn ufw_blocks_only_when_active_and_closed() {
    assert_eq!(ufw_blocks("Status: inactive\n"), None);
    assert_eq!(ufw_blocks(""), None);
    let both = "Status: active\n\nTo   Action  From\n--   ------  ----\n22/tcp ALLOW Anywhere\n80/tcp ALLOW Anywhere\n443/tcp ALLOW Anywhere\n";
    assert_eq!(ufw_blocks(both), None);
    let profile = "Status: active\n\nTo Action From\n-- ------ ----\nNginx Full ALLOW Anywhere\n";
    assert_eq!(ufw_blocks(profile), None);
    let only80 = "Status: active\n\nTo Action From\n-- ------ ----\n22/tcp ALLOW Anywhere\n80/tcp ALLOW Anywhere\n";
    assert!(ufw_blocks(only80).unwrap().contains("443"));
    let none = "Status: active\n\nTo Action From\n-- ------ ----\n22/tcp ALLOW Anywhere\n";
    assert!(ufw_blocks(none).unwrap().contains("80 and 443"));
}

#[test]
fn the_expiry_is_parsed_and_bounded() {
    assert_eq!(
        parse_not_after("notAfter=Feb  1 12:00:00 2027 GMT\n"),
        Some("2027-02-01".to_owned())
    );
    assert_eq!(parse_not_after("garbage"), None);
    assert_eq!(parse_not_after("notAfter=Foo 1 12:00:00 2027 GMT"), None);
    assert_eq!(parse_not_after("notAfter=Feb 40 12:00:00 2027 GMT"), None);
    let cmd = expiry_command(&DomainName::parse("blog.example.com").unwrap()).unwrap();
    assert!(cmd.to_command_line().contains("'-noout' '-enddate'"));
    assert!(!cmd.to_command_line().contains("privkey"));
}

#[test]
fn answers_are_parsed_from_the_last_response() {
    let a = parse_answer("HTTP/1.1 301 Moved\r\nLocation: https://blog.example.com/\r\nX-Ossiframe-App: blog\r\n\r\n").unwrap();
    assert_eq!(a.status, 301);
    assert_eq!(a.app.as_deref(), Some("blog"));
    assert_eq!(a.location.as_deref(), Some("https://blog.example.com/"));
    assert!(parse_answer("nothing").is_none());
}

fn domain() -> DomainName {
    DomainName::parse("blog.example.com").unwrap()
}

#[tokio::test]
async fn enabled_verification_needs_a_valid_certificate_and_the_redirect() {
    let slug = app_slug("blog").unwrap();
    let ok = Fake::new(|s| {
        let l = s.to_command_line();
        if l.contains("https://blog.example.com/") {
            (0, "HTTP/2 200\r\nx-ossiframe-app: blog\r\n\r\n".into())
        } else if l.contains("http://127.0.0.1/") {
            (
                0,
                "HTTP/1.1 301 Moved\r\nLocation: https://blog.example.com/\r\nX-Ossiframe-App: blog\r\n\r\n"
                    .into(),
            )
        } else {
            (0, String::new())
        }
    });
    let r = verify_enabled(&ok, &CancelToken::new(), &slug, &domain()).await;
    assert!(r.iter().all(|c| c.status == CheckStatus::Pass), "{r:?}");

    // A certificate that does not verify is an essential failure.
    let bad_cert = Fake::new(|s| {
        if s.to_command_line().contains("https://blog.example.com/") {
            (60, String::new())
        } else {
            (
                0,
                "HTTP/1.1 301 Moved\r\nLocation: https://blog.example.com/\r\nX-Ossiframe-App: blog\r\n\r\n".into(),
            )
        }
    });
    let r = verify_enabled(&bad_cert, &CancelToken::new(), &slug, &domain()).await;
    let https = r.iter().find(|c| c.id == "https").unwrap();
    assert!(https.essential && https.status == CheckStatus::Fail);
    assert!(https.detail.contains("does not verify"));

    // A failing renewal test is a warning, not an essential failure.
    let no_renew = Fake::new(|s| {
        let l = s.to_command_line();
        if l.contains("'renew'") {
            (1, String::new())
        } else if l.contains("https://blog.example.com/") {
            (0, "HTTP/2 200\r\nx-ossiframe-app: blog\r\n\r\n".into())
        } else if l.contains("http://127.0.0.1/") {
            (
                0,
                "HTTP/1.1 301 Moved\r\nLocation: https://blog.example.com/\r\nX-Ossiframe-App: blog\r\n\r\n"
                    .into(),
            )
        } else {
            (0, String::new())
        }
    });
    let r = verify_enabled(&no_renew, &CancelToken::new(), &slug, &domain()).await;
    let renew = r.iter().find(|c| c.id == "renewal-dry-run").unwrap();
    assert!(!renew.essential && renew.status == CheckStatus::Fail);
    assert!(
        r.iter()
            .filter(|c| c.essential)
            .all(|c| c.status == CheckStatus::Pass)
    );

    // A site that answers HTTP without redirecting fails.
    let no_redirect = Fake::new(|s| {
        if s.to_command_line().contains("https://blog.example.com/") {
            (0, "HTTP/2 200\r\nx-ossiframe-app: blog\r\n\r\n".into())
        } else {
            (0, "HTTP/1.1 200 OK\r\nX-Ossiframe-App: blog\r\n\r\n".into())
        }
    });
    let r = verify_enabled(&no_redirect, &CancelToken::new(), &slug, &domain()).await;
    assert_eq!(
        r.iter().find(|c| c.id == "redirect").unwrap().status,
        CheckStatus::Fail
    );
}

#[tokio::test]
async fn the_preflight_refuses_an_edited_site_a_wrong_address_and_a_closed_firewall() {
    let i = input(AppType::Static, true, false);
    let marker = nginx_marker(&i.slug);
    let cancel = CancelToken::new();
    let good = |host: &'static str, marker: String, resolves: &'static str, ufw: &'static str| {
        Fake::new(move |s| {
            let l = s.to_command_line();
            if l.contains("'/usr/bin/head'") {
                (0, format!("{marker}\n"))
            } else if l.contains("/usr/sbin/nginx") {
                (0, String::new())
            } else if l.contains("blog.example.com") && l.contains("ahostsv4") {
                (0, format!("{resolves} STREAM blog.example.com\n"))
            } else if l.contains("ahostsv4") {
                (0, format!("{host} STREAM host\n"))
            } else if l.contains("/usr/sbin/ufw") {
                (0, ufw.to_owned())
            } else {
                (0, String::new())
            }
        })
    };
    let plan = plan_of(&i, "203.0.113.7");
    let slug = plan_slug(&plan).unwrap();

    let ok = good(
        "203.0.113.7",
        marker.clone(),
        "203.0.113.7",
        "Status: inactive\n",
    );
    let msg = preflight_gate(&ok, &cancel, &plan, &slug).await.unwrap();
    assert!(msg.contains("resolves to 203.0.113.7"));
    assert!(msg.contains("provider"));

    let edited = good("203.0.113.7", "# someone's file".into(), "203.0.113.7", "");
    let e = preflight_gate(&edited, &cancel, &plan, &slug)
        .await
        .unwrap_err();
    assert!(e.contains("marker"));

    let wrong = good("203.0.113.7", marker.clone(), "198.51.100.9", "");
    let e = preflight_gate(&wrong, &cancel, &plan, &slug)
        .await
        .unwrap_err();
    assert!(
        e.contains("198.51.100.9") && e.contains("203.0.113.7"),
        "{e}"
    );

    let closed = good(
        "203.0.113.7",
        marker.clone(),
        "203.0.113.7",
        "Status: active\n\nTo Action From\n-- ------ ----\n22/tcp ALLOW Anywhere\n",
    );
    let e = preflight_gate(&closed, &cancel, &plan, &slug)
        .await
        .unwrap_err();
    assert!(e.contains("ufw"));

    // A server addressed by name is compared through its own resolution.
    let named = plan_of(&i, "server.example.net");
    let by_name = good("203.0.113.7", marker, "203.0.113.7", "");
    assert!(
        preflight_gate(&by_name, &cancel, &named, &slug)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_certificate_that_cannot_be_deleted_does_not_fail_the_removal() {
    let (step, file) = cert_delete_step(&domain()).unwrap();
    assert_eq!(step.mode, StepMode::Gate);
    assert!(file.path.contains("blog.example.com"));
    let mut plan = plan_of(&input(AppType::Static, true, false), "203.0.113.7");
    plan.steps.push(step);
    let fail = Fake::new(|_| (1, String::new()));
    let msg = run_gate(&fail, &CancelToken::new(), &plan, STEP_CERT_DELETE)
        .await
        .unwrap();
    assert!(msg.contains("could not be deleted"));
}
