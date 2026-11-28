//! The `journal` operation: `journalctl` with a unit, priority, time range,
//! text search and a cursor for tailing.
//!
//! ASSUMPTIONS (confirm in live verification, systemd 255 on Ubuntu 24.04):
//! - `--since=-15min`, `-1h`, `-6h`, `-24h`, `-7d` are accepted (relative
//!   times per `systemd.time(7)`; the `=` form keeps the leading `-` from
//!   being read as an option).
//! - `--show-cursor` ends the output with `-- cursor: s=...;i=...;b=...`.
//! - An unknown cursor makes `journalctl` fail with a message that mentions
//!   the cursor. That is treated as a gap.
//! - `--grep` exits 1 with no stderr when nothing matches. That is an empty
//!   result, not a failure.
use crate::common::{
    ADM_HINT, NOT_READABLE, Run, TIMED_OUT, bad_args, clean_lines, first_line, is_permission_error,
    keep_last, run,
};
use ossiframe_core::{CancelToken, ExecResult, Executor, OperationError};
use ossiframe_mod_linux_inventory::diagnostics::parse_unit;
use serde::{Deserialize, Serialize};

pub const MAX_LINES: u64 = 1000;
pub const MAX_GREP_CHARS: usize = 200;
pub const MAX_CURSOR_CHARS: usize = 512;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalArgs {
    unit: Option<String>,
    priority: Option<u64>,
    since: Option<String>,
    grep: Option<String>,
    lines: u64,
    cursor: Option<String>,
}

/// Validated arguments. Nothing here can alter the command's shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    unit: Option<String>,
    priority: Option<u8>,
    since: Option<&'static str>,
    grep: Option<String>,
    lines: usize,
    cursor: Option<String>,
}

/// `journalctl --since` value for an allowed range label.
fn since_value(label: &str) -> Option<&'static str> {
    Some(match label {
        "15m" => "-15min",
        "1h" => "-1h",
        "6h" => "-6h",
        "24h" => "-24h",
        "7d" => "-7d",
        _ => return None,
    })
}

/// Journal cursors are `s=<hex>;i=<hex>;b=<hex>;m=<hex>;t=<hex>;x=<hex>`.
pub fn valid_cursor(c: &str) -> bool {
    (1..=MAX_CURSOR_CHARS).contains(&c.len())
        && c.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'=' | b';' | b'_' | b'-'))
}

pub fn parse_args(args: serde_json::Value) -> Result<Query, String> {
    let a = bad_args::<JournalArgs>(args)?;
    let unit = a.unit.as_deref().map(parse_unit).transpose()?;
    let priority = match a.priority {
        None => None,
        Some(p) if p <= 7 => Some(p as u8),
        Some(_) => return Err("priority must be 0 to 7".to_owned()),
    };
    let since = match a.since.as_deref() {
        None => None,
        Some(s) => Some(since_value(s).ok_or("since must be 15m, 1h, 6h, 24h or 7d")?),
    };
    if let Some(g) = &a.grep {
        let n = g.chars().count();
        if n == 0 || n > MAX_GREP_CHARS || g.chars().any(char::is_control) {
            return Err("grep must be 1 to 200 characters without control characters".to_owned());
        }
    }
    if !(1..=MAX_LINES).contains(&a.lines) {
        return Err("lines must be 1 to 1000".to_owned());
    }
    if let Some(c) = &a.cursor
        && !valid_cursor(c)
    {
        return Err("invalid cursor".to_owned());
    }
    Ok(Query {
        unit,
        priority,
        since,
        grep: a.grep,
        lines: a.lines as usize,
        cursor: a.cursor,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalResult {
    pub observed_at: String,
    pub available: bool,
    /// Short reason when `available` is false.
    pub message: Option<String>,
    pub hint: Option<String>,
    pub lines: Vec<String>,
    /// Pass back as `cursor` to read what came after these lines.
    pub cursor: Option<String>,
    /// Lines were cut, or older pending lines were dropped.
    pub truncated: bool,
    /// The given cursor was no longer valid; the last lines were read instead.
    pub gap: bool,
    pub limitations: Vec<String>,
}

fn build_args(q: &Query, use_cursor: bool) -> Vec<String> {
    let mut a: Vec<String> = ["-o", "short-iso", "--no-pager", "--show-cursor"]
        .map(String::from)
        .to_vec();
    if let Some(u) = &q.unit {
        a.push(format!("--unit={u}"));
    }
    if let Some(p) = q.priority {
        a.push("-p".into());
        a.push(p.to_string());
    }
    // A cursor read continues from the cursor; a time range does not apply.
    if let (Some(s), false) = (q.since, use_cursor && q.cursor.is_some()) {
        a.push(format!("--since={s}"));
    }
    if let Some(g) = &q.grep {
        a.push(format!("--grep={g}"));
        a.push("--case-sensitive=false".into());
    }
    match (&q.cursor, use_cursor) {
        (Some(c), true) => a.push(format!("--after-cursor={c}")),
        _ => {
            a.push("-n".into());
            a.push(q.lines.to_string());
        }
    }
    a
}

/// Lines and the `-- cursor:` trailer of `journalctl --show-cursor` output.
/// Other `-- ` status lines (such as `-- No entries --`) are dropped.
pub fn parse_output(s: &str) -> (Vec<String>, Option<String>, bool) {
    let mut cursor = None;
    let mut body = Vec::new();
    for l in s.lines() {
        if let Some(c) = l.strip_prefix("-- cursor: ") {
            let c = c.trim();
            if valid_cursor(c) {
                cursor = Some(c.to_owned());
            }
        } else if !l.starts_with("-- ") {
            body.push(l);
        }
    }
    let (lines, cut) = clean_lines(body.into_iter());
    (lines, cursor, cut)
}

fn unavailable(observed_at: String, message: &str, hint: Option<&str>) -> JournalResult {
    JournalResult {
        observed_at,
        message: Some(message.to_owned()),
        hint: hint.map(str::to_owned),
        ..Default::default()
    }
}

enum Step {
    Ok(ExecResult),
    Failed(JournalResult),
}

async fn once(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: &str,
    q: &Query,
    use_cursor: bool,
) -> Result<Step, OperationError> {
    let args = build_args(q, use_cursor);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    Ok(match run(exec, cancel, "journalctl", &refs).await? {
        Run::TimedOut => Step::Failed(unavailable(observed_at.to_owned(), TIMED_OUT, None)),
        Run::Done(r) => Step::Ok(r),
    })
}

fn failed(observed_at: &str, r: &ExecResult) -> JournalResult {
    if is_permission_error(&r.stderr) {
        return unavailable(observed_at.to_owned(), NOT_READABLE, Some(ADM_HINT));
    }
    let detail = first_line(&r.stderr);
    unavailable(
        observed_at.to_owned(),
        &format!("journalctl failed: {detail}"),
        None,
    )
}

/// Exit 1 with nothing on stderr is how `--grep` reports "no match".
fn is_no_match(r: &ExecResult) -> bool {
    matches!(r.exit, ossiframe_core::ExitStatus::Code(1)) && r.stderr.trim().is_empty()
}

pub async fn journal(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    q: Query,
) -> Result<JournalResult, OperationError> {
    let mut gap = false;
    let mut r = match once(exec, cancel, &observed_at, &q, true).await? {
        Step::Failed(f) => return Ok(f),
        Step::Ok(r) => r,
    };
    if q.cursor.is_some()
        && !r.exit.success()
        && !is_no_match(&r)
        && r.stderr.to_ascii_lowercase().contains("cursor")
    {
        // The cursor is no longer in the journal: rotated or vacuumed.
        gap = true;
        r = match once(exec, cancel, &observed_at, &q, false).await? {
            Step::Failed(f) => return Ok(f),
            Step::Ok(r) => r,
        };
    }
    if !r.exit.success() && !is_no_match(&r) {
        return Ok(failed(&observed_at, &r));
    }
    let (mut lines, cursor, cut) = parse_output(&r.stdout);
    // After a cursor read the number of pending entries is not bounded by
    // `-n`, so only the newest `lines` are kept.
    let dropped = keep_last(&mut lines, q.lines);
    let mut limitations = Vec::new();
    if r.stderr.contains("not seeing messages") {
        limitations.push(
            "The SSH user cannot see the whole system journal; only its own messages are shown."
                .to_owned(),
        );
    }
    if gap {
        limitations.push(
            "The journal no longer has the previous position (rotated or vacuumed). The last lines are shown; entries in between are missing."
                .to_owned(),
        );
    }
    // With no new entries the position does not move.
    let cursor = cursor.or_else(|| if gap { None } else { q.cursor.clone() });
    Ok(JournalResult {
        observed_at,
        available: true,
        lines,
        cursor,
        truncated: cut || dropped || r.truncated,
        gap,
        limitations,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Script;
    use serde_json::json;

    fn q(v: serde_json::Value) -> Query {
        parse_args(v).unwrap()
    }

    #[test]
    fn hostile_args_are_rejected() {
        let long = "a".repeat(201);
        let cursor_long = "a".repeat(513);
        let bad = [
            json!({"lines": 5, "unit": "a b"}),
            json!({"lines": 5, "unit": "-x"}),
            json!({"lines": 5, "unit": "x;rm"}),
            json!({"lines": 5, "grep": "a\nb"}),
            json!({"lines": 5, "grep": "a\rb"}),
            json!({"lines": 5, "grep": "a\u{0}b"}),
            json!({"lines": 5, "grep": ""}),
            json!({"lines": 5, "grep": long}),
            json!({"lines": 5, "cursor": "s=1; rm -rf /"}),
            json!({"lines": 5, "cursor": "a'b"}),
            json!({"lines": 5, "cursor": "a\"b"}),
            json!({"lines": 5, "cursor": ""}),
            json!({"lines": 5, "cursor": cursor_long}),
            json!({"lines": 0}),
            json!({"lines": 1001}),
            json!({"lines": -1}),
            json!({"lines": 5, "priority": 8}),
            json!({"lines": 5, "since": "1y"}),
            json!({"lines": 5, "since": "-1h"}),
            json!({"lines": 5, "extra": 1}),
            json!({}),
            serde_json::Value::Null,
        ];
        for b in bad {
            assert!(parse_args(b.clone()).is_err(), "{b}");
        }
    }

    #[test]
    fn argv_for_a_first_read_and_a_cursor_read() {
        let first = q(json!({"unit": "ssh", "priority": 3, "since": "1h",
            "grep": "failed --pass", "lines": 200}));
        assert_eq!(
            build_args(&first, true),
            [
                "-o",
                "short-iso",
                "--no-pager",
                "--show-cursor",
                "--unit=ssh.service",
                "-p",
                "3",
                "--since=-1h",
                "--grep=failed --pass",
                "--case-sensitive=false",
                "-n",
                "200"
            ]
        );
        let tail = q(json!({"since": "1h", "lines": 50, "cursor": "s=ab;i=1f;b=2"}));
        let a = build_args(&tail, true);
        assert_eq!(a.last().unwrap(), "--after-cursor=s=ab;i=1f;b=2");
        assert!(!a.iter().any(|x| x == "-n" || x.starts_with("--since")));
    }

    #[test]
    fn parses_lines_and_cursor_trailer() {
        let out = "2025-01-01T00:00:00+0000 h sshd[1]: hello\n\
                   2025-01-01T00:00:01+0000 h sshd[1]: world\n\
                   -- cursor: s=abc123;i=1f;b=9;m=1;t=2;x=3\n";
        let (lines, cursor, cut) = parse_output(out);
        assert_eq!(lines.len(), 2);
        assert!(!cut);
        assert_eq!(cursor.as_deref(), Some("s=abc123;i=1f;b=9;m=1;t=2;x=3"));
        let (lines, cursor, _) = parse_output("-- No entries --\n");
        assert!(lines.is_empty() && cursor.is_none());
        // A cursor with unexpected characters is not returned.
        let (_, cursor, _) = parse_output("-- cursor: a b;c\n");
        assert!(cursor.is_none());
        let long = format!("{}\n", "x".repeat(600));
        let (lines, _, cut) = parse_output(&long);
        assert!(cut && lines[0].chars().count() == 512);
    }

    #[tokio::test]
    async fn runs_one_user_command() {
        let s = Script::new(vec![Script::ok(
            "2025-01-01T00:00:00+0000 h a: b\n-- cursor: s=1;i=2\n",
        )]);
        let r = journal(&s, &CancelToken::new(), "t".into(), q(json!({"lines": 10})))
            .await
            .unwrap();
        assert!(r.available && !r.gap && !r.truncated);
        assert_eq!(r.cursor.as_deref(), Some("s=1;i=2"));
        let seen = s.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].0, "journalctl");
        assert!(s.all_user());
    }

    #[tokio::test]
    async fn invalid_cursor_falls_back_to_last_lines_and_marks_a_gap() {
        let s = Script::new(vec![
            Script::fail(
                1,
                "Failed to seek to cursor: Cannot assign requested address\n",
            ),
            Script::ok("2025-01-01T00:00:00+0000 h a: b\n-- cursor: s=new;i=9\n"),
        ]);
        let r = journal(
            &s,
            &CancelToken::new(),
            "t".into(),
            q(json!({"lines": 20, "cursor": "s=old;i=1"})),
        )
        .await
        .unwrap();
        assert!(r.gap && r.available);
        assert_eq!(r.cursor.as_deref(), Some("s=new;i=9"));
        let seen = s.seen();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].1.iter().any(|a| a.starts_with("--after-cursor=")));
        assert!(seen[1].1.iter().any(|a| a == "-n"));
        assert!(s.all_user());
    }

    #[tokio::test]
    async fn pending_lines_over_the_limit_keep_the_newest_and_flag_truncated() {
        let body: String = (0..5)
            .map(|i| format!("2025-01-01T00:00:0{i}+0000 h a: m{i}\n"))
            .collect();
        let s = Script::new(vec![Script::ok(&format!("{body}-- cursor: s=z;i=1\n"))]);
        let r = journal(
            &s,
            &CancelToken::new(),
            "t".into(),
            q(json!({"lines": 2, "cursor": "s=a;i=1"})),
        )
        .await
        .unwrap();
        assert_eq!(r.lines.len(), 2);
        assert!(r.lines[1].ends_with("m4") && r.truncated && !r.gap);
    }

    #[tokio::test]
    async fn no_new_entries_keeps_the_cursor_and_no_match_is_not_an_error() {
        let s = Script::new(vec![Script::fail(1, "")]);
        let r = journal(
            &s,
            &CancelToken::new(),
            "t".into(),
            q(json!({"lines": 5, "grep": "zzz", "cursor": "s=a;i=1"})),
        )
        .await
        .unwrap();
        assert!(r.available && r.lines.is_empty() && !r.gap);
        assert_eq!(r.cursor.as_deref(), Some("s=a;i=1"));
    }

    #[tokio::test]
    async fn permission_denied_is_unavailable_with_a_hint() {
        let s = Script::new(vec![Script::fail(1, "Permission denied\n")]);
        let r = journal(&s, &CancelToken::new(), "t".into(), q(json!({"lines": 5})))
            .await
            .unwrap();
        assert!(!r.available);
        assert_eq!(r.message.as_deref(), Some("not readable by the SSH user"));
        assert!(r.hint.unwrap().contains("adm"));
    }

    #[tokio::test]
    async fn hostile_args_run_nothing() {
        let s = Script::new(vec![]);
        let ctx = ossiframe_core::OperationContext {
            exec: &s,
            cancel: &CancelToken::new(),
            observed_at: String::new(),
        };
        use ossiframe_core::Module;
        let e = crate::LinuxLogs
            .run("journal", json!({"lines": 5, "grep": "a\nb"}), &ctx)
            .await
            .unwrap_err();
        assert!(matches!(e, OperationError::InvalidArguments(_)));
        assert!(s.seen().is_empty());
    }
}
