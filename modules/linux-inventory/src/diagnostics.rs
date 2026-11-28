//! Read-only diagnostic operations with arguments: `service-status`,
//! `service-logs`, `nginx-error-log` and `http-check`.
//!
//! All commands run as the login user (`Privilege::User`). A permission error
//! makes the result `unavailable`; nothing is escalated. Arguments are
//! validated here, before any command runs.
//!
//! ASSUMPTION (confirm in live verification): the `systemctl show` property
//! names below exist on systemd 255 (Ubuntu 24.04), and `journalctl --quiet`
//! exits 0 with empty output when the login user may not read the journal.
use crate::inventory::{Probe, ProbeError, probe};
use ossiframe_core::{CancelToken, DomainName, ExecError, Executor};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_LINES: u8 = 200;
/// Longest log line returned; longer lines are cut and marked.
pub const MAX_LINE_CHARS: usize = 512;
pub const MAX_HEADERS: usize = 40;
const MAX_VALUE_CHARS: usize = 256;
/// Longer command output is not read further.
const MAX_INPUT_BYTES: usize = 256 * 1024;

const UNIT_SUFFIXES: [&str; 5] = [".service", ".socket", ".timer", ".target", ".mount"];

const STATUS_PROPERTIES: [&str; 11] = [
    "Id",
    "LoadState",
    "ActiveState",
    "SubState",
    "Result",
    "ExecMainStatus",
    "ExecMainCode",
    "NRestarts",
    "ActiveEnterTimestamp",
    "InactiveEnterTimestamp",
    "FragmentPath",
];

/// Headers that never leave this module (matched case-insensitively).
const DROPPED_HEADERS: [&str; 7] = [
    "set-cookie",
    "set-cookie2",
    "cookie",
    "authorization",
    "proxy-authorization",
    "www-authenticate",
    "x-api-key",
];

const NGINX_ERROR_LOG: &str = "/var/log/nginx/error.log";
const LOG_SENSITIVE: &str = "Log lines can contain sensitive data.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitArgs {
    unit: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitLinesArgs {
    unit: String,
    lines: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinesArgs {
    lines: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HostArgs {
    host: String,
}

fn bad_args<T: serde::de::DeserializeOwned>(args: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|_| "invalid arguments".to_owned())
}

/// A validated systemd unit name, with `.service` appended when no suffix
/// was given.
pub fn parse_unit(input: &str) -> Result<String, String> {
    let ok_chars = input
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'.' | b'_' | b':' | b'-'));
    if input.is_empty()
        || input.len() > 128
        || !ok_chars
        || input.starts_with('-')
        || input.starts_with('.')
        || input.contains("..")
    {
        return Err("invalid unit name".to_owned());
    }
    let Some((stem, _)) = input.rsplit_once('.') else {
        return Ok(format!("{input}.service"));
    };
    if stem.is_empty() || !UNIT_SUFFIXES.iter().any(|s| input.ends_with(s)) {
        return Err("unit must end in .service, .socket, .timer, .target or .mount".to_owned());
    }
    Ok(input.to_owned())
}

pub fn parse_lines(n: u64) -> Result<u8, String> {
    match u8::try_from(n) {
        Ok(v) if (1..=MAX_LINES).contains(&v) => Ok(v),
        _ => Err("lines must be 1 to 200".to_owned()),
    }
}

pub fn parse_host(input: &str) -> Result<DomainName, String> {
    DomainName::parse(input).map_err(|e| e.to_string())
}

pub fn status_args(args: serde_json::Value) -> Result<String, String> {
    parse_unit(&bad_args::<UnitArgs>(args)?.unit)
}

pub fn logs_args(args: serde_json::Value) -> Result<(String, u8), String> {
    let a = bad_args::<UnitLinesArgs>(args)?;
    Ok((parse_unit(&a.unit)?, parse_lines(a.lines)?))
}

pub fn nginx_args(args: serde_json::Value) -> Result<u8, String> {
    parse_lines(bad_args::<LinesArgs>(args)?.lines)
}

pub fn http_args(args: serde_json::Value) -> Result<DomainName, String> {
    parse_host(&bad_args::<HostArgs>(args)?.host)
}

fn clean(s: &str, max: usize) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect()
}

// ---- service-status -------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub observed_at: String,
    pub available: bool,
    pub unit: String,
    /// Only the fixed properties; absent ones are not listed.
    pub properties: BTreeMap<String, String>,
    pub limitations: Vec<String>,
    pub probe_errors: Vec<ProbeError>,
}

/// Parses `Key=Value` lines, keeping only the fixed properties. `None` when
/// none of them is present.
pub fn parse_status(s: &str) -> Option<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for line in s.lines().take(1000) {
        if let Some((k, v)) = line.split_once('=')
            && STATUS_PROPERTIES.contains(&k)
        {
            map.entry(k.to_owned())
                .or_insert_with(|| clean(v, MAX_VALUE_CHARS));
        }
    }
    if map.is_empty() { None } else { Some(map) }
}

fn failed<T>(probe: &'static str, message: String, f: impl FnOnce(Vec<ProbeError>) -> T) -> T {
    f(vec![ProbeError { probe, message }])
}

pub async fn service_status(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    unit: String,
) -> Result<ServiceStatus, ExecError> {
    let prop = format!("--property={}", STATUS_PROPERTIES.join(","));
    let args = ["show", unit.as_str(), prop.as_str(), "--no-pager"];
    let out = match probe(exec, "systemctl", &args, cancel).await {
        Probe::Output(o) => o,
        Probe::Failed(m) => {
            return Ok(failed("serviceStatus", m, |probe_errors| ServiceStatus {
                observed_at,
                unit,
                probe_errors,
                ..Default::default()
            }));
        }
        Probe::Abort(e) => return Err(e),
    };
    let Some(properties) = parse_status(&out) else {
        return Ok(failed(
            "serviceStatus",
            "output not recognized".into(),
            |probe_errors| ServiceStatus {
                observed_at,
                unit,
                probe_errors,
                ..Default::default()
            },
        ));
    };
    Ok(ServiceStatus {
        observed_at,
        available: true,
        unit,
        properties,
        ..Default::default()
    })
}

// ---- service-logs and nginx-error-log -------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLines {
    pub observed_at: String,
    pub available: bool,
    /// The unit for `service-logs`; `None` for the NGINX error log.
    pub unit: Option<String>,
    pub lines: Vec<String>,
    pub limitations: Vec<String>,
    pub probe_errors: Vec<ProbeError>,
}

/// At most `max` non-empty lines, each cut at [`MAX_LINE_CHARS`]. The flag is
/// true when any line was cut.
pub fn parse_log(s: &str, max: u8) -> (Vec<String>, bool) {
    let mut cut = false;
    let mut lines = Vec::new();
    for raw in s.lines().filter(|l| !l.trim().is_empty()) {
        if lines.len() == usize::from(max) {
            break;
        }
        let line: String = raw
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        if line.chars().count() > MAX_LINE_CHARS {
            cut = true;
        }
        lines.push(line.chars().take(MAX_LINE_CHARS).collect());
    }
    (lines, cut)
}

async fn log_lines(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    (probe_name, program): (&'static str, &str),
    args: &[&str],
    unit: Option<String>,
    max: u8,
) -> Result<LogLines, ExecError> {
    match probe(exec, program, args, cancel).await {
        Probe::Output(o) => {
            let (lines, cut) = parse_log(&o[..floor(&o, MAX_INPUT_BYTES)], max);
            let mut limitations = vec![LOG_SENSITIVE.to_owned()];
            if cut {
                limitations.push(format!("Lines longer than {MAX_LINE_CHARS} were cut."));
            }
            if lines.is_empty() {
                limitations.push(
                    "No lines were returned: there may be no entries, or the login user may not be allowed to read them."
                        .to_owned(),
                );
            }
            Ok(LogLines {
                observed_at,
                available: true,
                unit,
                lines,
                limitations,
                probe_errors: Vec::new(),
            })
        }
        Probe::Failed(m) => Ok(LogLines {
            observed_at,
            unit,
            limitations: vec![LOG_SENSITIVE.to_owned()],
            probe_errors: vec![ProbeError {
                probe: probe_name,
                message: m,
            }],
            ..Default::default()
        }),
        Probe::Abort(e) => Err(e),
    }
}

/// Largest char boundary at or below `max`.
fn floor(s: &str, max: usize) -> usize {
    let mut i = max.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub async fn service_logs(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    unit: String,
    lines: u8,
) -> Result<LogLines, ExecError> {
    let unit_arg = format!("--unit={unit}");
    let n = lines.to_string();
    let args = [
        unit_arg.as_str(),
        "-n",
        n.as_str(),
        "--no-pager",
        "-o",
        "short-iso",
        "--quiet",
    ];
    log_lines(
        exec,
        cancel,
        observed_at,
        ("journal", "journalctl"),
        &args,
        Some(unit),
        lines,
    )
    .await
}

pub async fn nginx_error_log(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    lines: u8,
) -> Result<LogLines, ExecError> {
    let n = lines.to_string();
    let args = ["-n", n.as_str(), "--", NGINX_ERROR_LOG];
    log_lines(
        exec,
        cancel,
        observed_at,
        ("nginxErrorLog", "tail"),
        &args,
        None,
        lines,
    )
    .await
}

// ---- http-check -----------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpCheck {
    pub observed_at: String,
    pub available: bool,
    pub host: String,
    pub status_code: Option<u16>,
    pub headers: Vec<Header>,
    pub limitations: Vec<String>,
    pub probe_errors: Vec<ProbeError>,
}

/// Parses `curl -D -` output: the first `HTTP/x.y NNN` line and the headers
/// that follow it, without credential-bearing headers. The flag is true when
/// the header list was cut at [`MAX_HEADERS`]. `None` without a status line.
pub fn parse_http(s: &str) -> Option<(u16, Vec<Header>, bool)> {
    let mut it = s.lines().take(500).map(|l| l.trim_end_matches('\r'));
    let status = loop {
        let line = it.next()?;
        if let Some(rest) = line.strip_prefix("HTTP/") {
            let mut parts = rest.split_whitespace();
            let version = parts.next()?;
            let code = parts.next()?;
            let version_ok =
                !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.');
            if !version_ok || code.len() != 3 {
                return None;
            }
            let code: u16 = code.parse().ok()?;
            if !(100..=599).contains(&code) {
                return None;
            }
            break code;
        }
    };
    let mut headers = Vec::new();
    let mut cut = false;
    for line in it {
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || DROPPED_HEADERS.contains(&name.to_ascii_lowercase().as_str())
        {
            continue;
        }
        if headers.len() == MAX_HEADERS {
            cut = true;
            break;
        }
        headers.push(Header {
            name: name.chars().take(64).collect(),
            value: clean(value, MAX_VALUE_CHARS),
        });
    }
    Some((status, headers, cut))
}

pub async fn http_check(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    host: DomainName,
) -> Result<HttpCheck, ExecError> {
    let host = host.as_str().to_owned();
    let header = format!("Host: {host}");
    let args = [
        "-sS",
        "-o",
        "/dev/null",
        "-D",
        "-",
        "--max-time",
        "5",
        "--max-redirs",
        "0",
        "--noproxy",
        "*",
        "-H",
        header.as_str(),
        "http://127.0.0.1/",
    ];
    let out = match probe(exec, "curl", &args, cancel).await {
        Probe::Output(o) => o,
        Probe::Failed(m) => {
            return Ok(failed("httpCheck", m, |probe_errors| HttpCheck {
                observed_at,
                host,
                probe_errors,
                ..Default::default()
            }));
        }
        Probe::Abort(e) => return Err(e),
    };
    let Some((code, headers, cut)) = parse_http(&out[..floor(&out, MAX_INPUT_BYTES)]) else {
        return Ok(failed(
            "httpCheck",
            "output not recognized".into(),
            |probe_errors| HttpCheck {
                observed_at,
                host,
                probe_errors,
                ..Default::default()
            },
        ));
    };
    let mut limitations = vec![
        "Headers only, from http://127.0.0.1/ on the server; redirects are not followed."
            .to_owned(),
        "Credential headers (cookies, authorization) are removed.".to_owned(),
    ];
    if cut {
        limitations.push(format!("Only the first {MAX_HEADERS} headers are listed."));
    }
    Ok(HttpCheck {
        observed_at,
        available: true,
        host,
        status_code: Some(code),
        headers,
        limitations,
        probe_errors: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use ossiframe_core::{CommandSpec, ExecResult, ExitStatus, Privilege};
    use std::sync::Mutex;

    struct Fake {
        code: i32,
        stdout: &'static str,
        stderr: &'static str,
        seen: Mutex<Vec<CommandSpec>>,
    }
    fn fake(code: i32, stdout: &'static str, stderr: &'static str) -> Fake {
        Fake {
            code,
            stdout,
            stderr,
            seen: Mutex::new(Vec::new()),
        }
    }
    #[async_trait]
    impl Executor for Fake {
        async fn run(&self, spec: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
            self.seen.lock().unwrap().push(spec.clone());
            Ok(ExecResult {
                exit: ExitStatus::Code(self.code),
                stdout: self.stdout.into(),
                stderr: self.stderr.into(),
                truncated: false,
            })
        }
    }
    fn argv(f: &Fake) -> (String, Vec<String>, Privilege) {
        let s = f.seen.lock().unwrap();
        assert_eq!(s.len(), 1);
        (
            s[0].program().to_owned(),
            s[0].args().to_vec(),
            s[0].privilege(),
        )
    }

    #[test]
    fn hostile_unit_names_are_rejected() {
        for bad in [
            "",
            "-x.service",
            "a b.service",
            "../x.service",
            "a/b.service",
            "a..b.service",
            ".service",
            "x.service;id",
            "x$(id).service",
            "x\0.service",
            "x\n.service",
            "x.conf",
            "x.service.bak",
            "a|b",
            "é.service",
        ] {
            assert!(parse_unit(bad).is_err(), "{bad:?}");
        }
        assert!(parse_unit(&"a".repeat(129)).is_err());
        assert_eq!(parse_unit("nginx").unwrap(), "nginx.service");
        assert_eq!(
            parse_unit("getty@tty1.service").unwrap(),
            "getty@tty1.service"
        );
        assert_eq!(parse_unit("apt-daily.timer").unwrap(), "apt-daily.timer");
    }

    #[test]
    fn lines_must_be_an_integer_from_1_to_200() {
        for bad in [
            serde_json::json!({"lines": 0}),
            serde_json::json!({"lines": 201}),
            serde_json::json!({"lines": "5"}),
            serde_json::json!({"lines": -1}),
            serde_json::json!({"lines": 5.5}),
            serde_json::json!({"lines": 5.0}),
            serde_json::json!({"lines": 5, "extra": 1}),
            serde_json::json!({}),
            serde_json::Value::Null,
        ] {
            assert!(nginx_args(bad.clone()).is_err(), "{bad}");
        }
        assert_eq!(nginx_args(serde_json::json!({"lines": 1})).unwrap(), 1);
        assert_eq!(nginx_args(serde_json::json!({"lines": 200})).unwrap(), 200);
        assert!(logs_args(serde_json::json!({"unit": "ssh", "lines": 0})).is_err());
        assert!(logs_args(serde_json::json!({"unit": "ssh", "lines": 5, "x": 1})).is_err());
        assert!(status_args(serde_json::json!({"unit": "ssh", "x": 1})).is_err());
        assert!(status_args(serde_json::json!({"unit": 5})).is_err());
        assert_eq!(
            logs_args(serde_json::json!({"unit": "ssh", "lines": 7})).unwrap(),
            ("ssh.service".to_owned(), 7)
        );
    }

    #[test]
    fn host_must_be_a_domain_name() {
        for bad in [
            "",
            "localhost",
            "127.0.0.1",
            "a b.com",
            "x.com\r\nX: y",
            "-a.com",
        ] {
            assert!(
                http_args(serde_json::json!({ "host": bad })).is_err(),
                "{bad:?}"
            );
        }
        assert!(http_args(serde_json::json!({"host": "a.com", "x": 1})).is_err());
        assert_eq!(
            http_args(serde_json::json!({"host": "Example.com"}))
                .unwrap()
                .as_str(),
            "example.com"
        );
    }

    #[test]
    fn status_parser_keeps_only_fixed_properties() {
        let m =
            parse_status("Id=ssh.service\nActiveState=failed\nEnvironment=SECRET=1\nNRestarts=3\n")
                .unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m["ActiveState"], "failed");
        assert!(!m.contains_key("Environment"));
        assert!(parse_status("").is_none());
        assert!(parse_status("Environment=A=b\nnonsense").is_none());
    }

    #[tokio::test]
    async fn service_status_runs_one_user_command() {
        let f = fake(
            0,
            "Id=ssh.service\nLoadState=loaded\nActiveState=active\n",
            "",
        );
        let r = service_status(&f, &CancelToken::new(), "t".into(), "ssh.service".into())
            .await
            .unwrap();
        assert!(r.available);
        assert_eq!(r.properties["LoadState"], "loaded");
        let (p, a, pr) = argv(&f);
        assert_eq!(p, "systemctl");
        assert_eq!(
            a,
            [
                "show",
                "ssh.service",
                "--property=Id,LoadState,ActiveState,SubState,Result,ExecMainStatus,ExecMainCode,NRestarts,ActiveEnterTimestamp,InactiveEnterTimestamp,FragmentPath",
                "--no-pager"
            ]
        );
        assert_eq!(pr, Privilege::User);
        let bad = fake(0, "garbage", "");
        let r = service_status(&bad, &CancelToken::new(), "t".into(), "a.service".into())
            .await
            .unwrap();
        assert!(!r.available && r.properties.is_empty());
    }

    #[test]
    fn log_parser_caps_lines_and_length() {
        let long = "x".repeat(MAX_LINE_CHARS + 10);
        let input = format!("a\n\n{long}\nc\nd\n");
        let (lines, cut) = parse_log(&input, 3);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].chars().count(), MAX_LINE_CHARS);
        assert!(cut);
        let (lines, cut) = parse_log("", 3);
        assert!(lines.is_empty() && !cut);
    }

    #[tokio::test]
    async fn service_logs_argv_and_permission_error() {
        let f = fake(0, "2025-01-01T00:00:00+0000 h ssh[1]: hi\n", "");
        let r = service_logs(
            &f,
            &CancelToken::new(),
            "t".into(),
            "ssh.service".into(),
            20,
        )
        .await
        .unwrap();
        assert!(r.available && r.lines.len() == 1);
        assert!(r.limitations.iter().any(|l| l.contains("sensitive")));
        let (p, a, pr) = argv(&f);
        assert_eq!(p, "journalctl");
        assert_eq!(
            a,
            [
                "--unit=ssh.service",
                "-n",
                "20",
                "--no-pager",
                "-o",
                "short-iso",
                "--quiet"
            ]
        );
        assert_eq!(pr, Privilege::User);
        let denied = fake(1, "", "Failed to open journal: Permission denied\n");
        let r = service_logs(
            &denied,
            &CancelToken::new(),
            "t".into(),
            "ssh.service".into(),
            5,
        )
        .await
        .unwrap();
        assert!(!r.available && r.lines.is_empty());
        assert!(r.probe_errors[0].message.contains("Permission denied"));
        assert_eq!(
            denied.seen.lock().unwrap().len(),
            1,
            "no retry or escalation"
        );
    }

    #[tokio::test]
    async fn nginx_error_log_argv_and_permission_error() {
        let f = fake(0, "2025/01/01 error line\n", "");
        let r = nginx_error_log(&f, &CancelToken::new(), "t".into(), 10)
            .await
            .unwrap();
        assert!(r.available && r.unit.is_none());
        let (p, a, pr) = argv(&f);
        assert_eq!(p, "tail");
        assert_eq!(a, ["-n", "10", "--", "/var/log/nginx/error.log"]);
        assert_eq!(pr, Privilege::User);
        for err in [
            "tail: cannot open '/var/log/nginx/error.log' for reading: Permission denied",
            "tail: cannot open '/var/log/nginx/error.log' for reading: No such file or directory",
        ] {
            let d = fake(1, "", err);
            let r = nginx_error_log(&d, &CancelToken::new(), "t".into(), 10)
                .await
                .unwrap();
            assert!(!r.available && r.lines.is_empty());
            assert_eq!(r.probe_errors.len(), 1);
        }
    }

    const RESPONSE: &str = "HTTP/1.1 301 Moved Permanently\r\nServer: nginx\r\nSet-Cookie: s=1\r\nset-cookie: t=2\r\nLocation: https://a.com/\r\nAuthorization: Bearer x\r\nProxy-Authorization: y\r\nWWW-Authenticate: Basic\r\nX-Api-Key: k\r\nCookie: c=1\r\nContent-Type: text/html\r\n\r\n";

    #[test]
    fn http_parser_drops_credential_headers() {
        let (code, headers, cut) = parse_http(RESPONSE).unwrap();
        assert_eq!(code, 301);
        assert!(!cut);
        let names: Vec<_> = headers.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Server", "Location", "Content-Type"]);
        assert!(parse_http("").is_none());
        assert!(parse_http("curl: (7) failed").is_none());
        assert!(parse_http("HTTP/1.1 99 x\r\n").is_none());
        assert!(parse_http("HTTP/1.1 abc x\r\n").is_none());
        let many: String = (0..60).map(|i| format!("X-{i}: v\r\n")).collect();
        let (_, headers, cut) = parse_http(&format!("HTTP/2 200\r\n{many}\r\n")).unwrap();
        assert_eq!(headers.len(), MAX_HEADERS);
        assert!(cut);
    }

    #[tokio::test]
    async fn http_check_argv_result_and_failure() {
        let f = fake(0, RESPONSE, "");
        let host = parse_host("a.com").unwrap();
        let r = http_check(&f, &CancelToken::new(), "t".into(), host)
            .await
            .unwrap();
        assert!(r.available);
        assert_eq!(r.status_code, Some(301));
        assert!(
            r.headers
                .iter()
                .all(|h| !h.name.eq_ignore_ascii_case("set-cookie"))
        );
        let (p, a, pr) = argv(&f);
        assert_eq!(p, "curl");
        assert_eq!(
            a,
            [
                "-sS",
                "-o",
                "/dev/null",
                "-D",
                "-",
                "--max-time",
                "5",
                "--max-redirs",
                "0",
                "--noproxy",
                "*",
                "-H",
                "Host: a.com",
                "http://127.0.0.1/"
            ]
        );
        assert_eq!(pr, Privilege::User);
        let d = fake(7, "", "curl: (7) Failed to connect to 127.0.0.1 port 80\n");
        let host = parse_host("a.com").unwrap();
        let r = http_check(&d, &CancelToken::new(), "t".into(), host)
            .await
            .unwrap();
        assert!(!r.available && r.status_code.is_none() && r.probe_errors.len() == 1);
    }
}
