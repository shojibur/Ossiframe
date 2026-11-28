//! The `file` operation: fixed log files read with `stat` and `tail`, and an
//! offset for tailing. The frontend picks a source name, never a path.
//!
//! Rotation is detected by file identity (device and inode), not by name:
//! - identity changed: the file was rotated; the new file is read from its
//!   start;
//! - same identity, size below the saved offset: truncated in place; read
//!   from the start;
//! - same identity, size above the offset: read from the offset. At most
//!   [`READ_LIMIT`] bytes are read; with more pending, only the last
//!   [`READ_LIMIT`] bytes are read and the rest is counted as skipped.
//!
//! ASSUMPTION (confirm in live verification): GNU `stat -c '%d %i %s'` prints
//! the device number, inode and size in bytes.
//!
//! Race between `stat` and `tail`: the offset only advances by bytes read
//! (capped by the size seen), and a last line without a newline is held back
//! until it is complete, so a growing file can repeat bytes but not skip them.
//! The first read (`tail -n`) takes the size from before the read for the same
//! reason; a line written in between can appear twice.
use crate::common::{
    ADM_HINT, NOT_READABLE, Run, TIMED_OUT, bad_args, clean_lines, first_line, is_permission_error,
    keep_last, run,
};
use ossiframe_core::{CancelToken, ExecResult, Executor, OperationError};
use serde::{Deserialize, Serialize};

pub const DEFAULT_LINES: u64 = 200;
pub const MAX_LINES: u64 = 1000;
/// Most bytes read in one tail call.
pub const READ_LIMIT: u64 = 256 * 1024;
/// Most lines returned by one tail call; older ones are dropped and flagged.
pub const MAX_RETURNED_LINES: usize = 5000;
/// A last line without a newline is held back only below this size.
const HOLD_MAX: usize = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    NginxAccess,
    NginxError,
    PhpFpm,
    MysqlError,
}

impl Source {
    pub fn path(self) -> &'static str {
        match self {
            Source::NginxAccess => "/var/log/nginx/access.log",
            Source::NginxError => "/var/log/nginx/error.log",
            Source::PhpFpm => "/var/log/php8.3-fpm.log",
            Source::MysqlError => "/var/log/mysql/error.log",
        }
    }
}

/// Identity and read offset of a file. Whatever the frontend sends is
/// compared with the server's `stat`, never trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub dev: u64,
    pub ino: u64,
    pub offset: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileArgs {
    source: Source,
    lines: Option<u64>,
    position: Option<Position>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Query {
    pub source: Source,
    pub lines: usize,
    pub position: Option<Position>,
}

pub fn parse_args(args: serde_json::Value) -> Result<Query, String> {
    let a = bad_args::<FileArgs>(args)?;
    let lines = a.lines.unwrap_or(DEFAULT_LINES);
    if !(1..=MAX_LINES).contains(&lines) {
        return Err("lines must be 1 to 1000".to_owned());
    }
    Ok(Query {
        source: a.source,
        lines: lines as usize,
        position: a.position,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileResult {
    pub observed_at: String,
    pub available: bool,
    pub message: Option<String>,
    pub hint: Option<String>,
    pub lines: Vec<String>,
    /// Pass back as `position` to read what was appended after these lines.
    pub position: Option<Position>,
    /// The file was rotated or truncated since `position`.
    pub rotated: bool,
    /// Bytes between the saved offset and the bytes read that were not read.
    pub skipped_bytes: u64,
    pub truncated: bool,
    pub limitations: Vec<String>,
}

fn unavailable(observed_at: &str, message: &str, hint: Option<&str>) -> FileResult {
    FileResult {
        observed_at: observed_at.to_owned(),
        message: Some(message.to_owned()),
        hint: hint.map(str::to_owned),
        ..Default::default()
    }
}

fn failed(observed_at: &str, what: &str, r: &ExecResult) -> FileResult {
    if is_permission_error(&r.stderr) {
        return unavailable(observed_at, NOT_READABLE, Some(ADM_HINT));
    }
    unavailable(
        observed_at,
        &format!("{what} failed: {}", first_line(&r.stderr)),
        None,
    )
}

/// `(dev, ino, size)` from `stat -c '%d %i %s'` output.
pub fn parse_stat(s: &str) -> Option<(u64, u64, u64)> {
    let mut it = s.split_whitespace();
    let t = (
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    );
    it.next().is_none().then_some(t)
}

/// The usable part of a chunk read at some file offset: the text to turn
/// into lines and how many bytes of the chunk count as consumed.
///
/// `drop_first` removes a first line that started before the chunk. With
/// `hold_partial`, a last line without a newline is left for the next read
/// (when it is short).
pub fn split_chunk(out: &str, drop_first: bool, hold_partial: bool) -> (&str, usize) {
    let mut start = 0;
    if drop_first {
        match out.find('\n') {
            Some(i) => start = i + 1,
            // One huge line: nothing usable in this chunk.
            None => return ("", out.len()),
        }
    }
    let mut end = out.len();
    if hold_partial && end > start && !out.ends_with('\n') {
        match out[start..].rfind('\n') {
            Some(i) => end = start + i + 1,
            None if out.len() - start < HOLD_MAX => return ("", start),
            None => {}
        }
    }
    (&out[start..end], end)
}

enum Step {
    Ok(ExecResult),
    Failed(FileResult),
}

async fn step(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: &str,
    program: &str,
    args: &[&str],
    what: &str,
) -> Result<Step, OperationError> {
    Ok(match run(exec, cancel, program, args).await? {
        Run::TimedOut => Step::Failed(unavailable(observed_at, TIMED_OUT, None)),
        Run::Done(r) if r.exit.success() => Step::Ok(r),
        Run::Done(r) => Step::Failed(failed(observed_at, what, &r)),
    })
}

pub async fn file(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
    q: Query,
) -> Result<FileResult, OperationError> {
    let path = q.source.path();
    let st = match step(
        exec,
        cancel,
        &observed_at,
        "stat",
        &["-c", "%d %i %s", "--", path],
        "stat",
    )
    .await?
    {
        Step::Failed(f) => return Ok(f),
        Step::Ok(r) => r,
    };
    let Some((dev, ino, size)) = parse_stat(&st.stdout) else {
        return Ok(unavailable(
            &observed_at,
            "unexpected output from stat",
            None,
        ));
    };
    let Some(pos) = q.position else {
        // First read: the last lines.
        let n = q.lines.to_string();
        let r = match step(
            exec,
            cancel,
            &observed_at,
            "tail",
            &["-n", &n, "--", path],
            "tail",
        )
        .await?
        {
            Step::Failed(f) => return Ok(f),
            Step::Ok(r) => r,
        };
        let (mut lines, cut) = clean_lines(r.stdout.lines());
        let dropped = keep_last(&mut lines, q.lines);
        return Ok(FileResult {
            observed_at,
            available: true,
            lines,
            position: Some(Position {
                dev,
                ino,
                offset: size,
            }),
            truncated: cut || dropped || r.truncated,
            ..Default::default()
        });
    };
    let rotated = pos.dev != dev || pos.ino != ino || size < pos.offset;
    let start = if rotated { 0 } else { pos.offset };
    let new_pos = |offset| Some(Position { dev, ino, offset });
    if start == size {
        return Ok(FileResult {
            observed_at,
            available: true,
            position: new_pos(size),
            rotated,
            limitations: rotation_note(rotated),
            ..Default::default()
        });
    }
    let pending = size - start;
    let (chunk_start, expected, skipped, arg) = if pending <= READ_LIMIT {
        (start, pending, 0, format!("+{}", start + 1))
    } else {
        let skipped = pending - READ_LIMIT;
        (start + skipped, READ_LIMIT, skipped, READ_LIMIT.to_string())
    };
    let r = match step(
        exec,
        cancel,
        &observed_at,
        "tail",
        &["-c", &arg, "--", path],
        "tail",
    )
    .await?
    {
        Step::Failed(f) => return Ok(f),
        Step::Ok(r) => r,
    };
    let (text, consumed) = split_chunk(&r.stdout, skipped > 0, !r.truncated);
    let (mut lines, cut) = clean_lines(text.lines());
    let dropped = keep_last(&mut lines, MAX_RETURNED_LINES);
    // Lossy decoding can make the text longer than the bytes read, so the
    // advance never passes what `stat` showed.
    let offset = chunk_start + (consumed as u64).min(expected);
    let mut limitations = rotation_note(rotated);
    if skipped > 0 {
        limitations.push(format!(
            "{skipped} bytes were skipped because more than {} KiB was pending.",
            READ_LIMIT / 1024
        ));
    }
    Ok(FileResult {
        observed_at,
        available: true,
        lines,
        position: new_pos(offset),
        rotated,
        skipped_bytes: skipped,
        truncated: cut || dropped || r.truncated,
        limitations,
        ..Default::default()
    })
}

fn rotation_note(rotated: bool) -> Vec<String> {
    if rotated {
        vec![
            "Log rotated; entries between the last read and the rotation may be missing."
                .to_owned(),
        ]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Script;
    use serde_json::json;

    fn q(v: serde_json::Value) -> Query {
        parse_args(v).unwrap()
    }
    fn pos(offset: u64) -> serde_json::Value {
        json!({"dev": 5, "ino": 7, "offset": offset})
    }
    async fn go(s: &Script, v: serde_json::Value) -> FileResult {
        file(s, &CancelToken::new(), "t".into(), q(v))
            .await
            .unwrap()
    }

    #[test]
    fn hostile_args_are_rejected() {
        let bad = [
            json!({"source": "passwd"}),
            json!({"source": "/etc/passwd"}),
            json!({"source": "nginx-error", "path": "/etc/shadow"}),
            json!({"source": "nginx-error", "lines": 0}),
            json!({"source": "nginx-error", "lines": 1001}),
            json!({"source": "nginx-error", "lines": -1}),
            json!({"source": "nginx-error", "position": {"dev": 1, "ino": 2}}),
            json!({"source": "nginx-error", "position": {"dev": 1, "ino": 2, "offset": -5}}),
            json!({"source": "nginx-error", "position": {"dev": 1, "ino": 2, "offset": 1, "x": 1}}),
            json!({}),
            serde_json::Value::Null,
        ];
        for b in bad {
            assert!(parse_args(b.clone()).is_err(), "{b}");
        }
        assert_eq!(q(json!({"source": "php-fpm"})).lines, 200);
        assert_eq!(Source::MysqlError.path(), "/var/log/mysql/error.log");
    }

    #[test]
    fn stat_output_parses_strictly() {
        assert_eq!(parse_stat("2049 131 4096\n"), Some((2049, 131, 4096)));
        for bad in ["", "1 2", "1 2 x", "1 2 3 4", "-1 2 3"] {
            assert_eq!(parse_stat(bad), None, "{bad}");
        }
    }

    #[tokio::test]
    async fn first_read_runs_stat_then_tail_as_the_login_user() {
        let s = Script::new(vec![Script::ok("5 7 1000\n"), Script::ok("a\nb\n")]);
        let r = go(&s, json!({"source": "nginx-error", "lines": 50})).await;
        assert_eq!(r.lines, ["a", "b"]);
        assert_eq!(
            r.position,
            Some(Position {
                dev: 5,
                ino: 7,
                offset: 1000
            })
        );
        let seen = s.seen();
        assert_eq!(seen[0].0, "stat");
        assert_eq!(
            seen[0].1,
            ["-c", "%d %i %s", "--", "/var/log/nginx/error.log"]
        );
        assert_eq!(seen[1].0, "tail");
        assert_eq!(seen[1].1, ["-n", "50", "--", "/var/log/nginx/error.log"]);
        assert!(s.all_user());
    }

    #[tokio::test]
    async fn tail_reads_from_the_offset_and_advances_by_bytes_read() {
        let s = Script::new(vec![Script::ok("5 7 1010\n"), Script::ok("new1\nnew2\n")]);
        let r = go(&s, json!({"source": "nginx-access", "position": pos(1000)})).await;
        assert_eq!(r.lines, ["new1", "new2"]);
        assert!(!r.rotated && r.skipped_bytes == 0);
        assert_eq!(r.position.unwrap().offset, 1010);
        assert_eq!(
            s.seen()[1].1,
            ["-c", "+1001", "--", "/var/log/nginx/access.log"]
        );
        assert!(s.all_user());
    }

    #[tokio::test]
    async fn no_growth_runs_no_tail() {
        let s = Script::new(vec![Script::ok("5 7 1000\n")]);
        let r = go(&s, json!({"source": "php-fpm", "position": pos(1000)})).await;
        assert!(r.available && r.lines.is_empty() && !r.rotated);
        assert_eq!(r.position.unwrap().offset, 1000);
        assert_eq!(s.seen().len(), 1);
    }

    #[tokio::test]
    async fn inode_change_is_a_rotation_read_from_the_start() {
        let s = Script::new(vec![Script::ok("5 99 30\n"), Script::ok("x\ny\n")]);
        let r = go(&s, json!({"source": "nginx-error", "position": pos(5000)})).await;
        assert!(r.rotated);
        assert_eq!(r.lines, ["x", "y"]);
        assert_eq!(r.position.unwrap().ino, 99);
        assert_eq!(s.seen()[1].1[1], "+1");
        assert!(r.limitations[0].contains("rotated"));
        // A different device counts too.
        let s = Script::new(vec![Script::ok("6 7 4\n"), Script::ok("z\n")]);
        assert!(
            go(&s, json!({"source": "nginx-error", "position": pos(1)}))
                .await
                .rotated
        );
    }

    #[tokio::test]
    async fn smaller_size_is_a_truncation_in_place() {
        let s = Script::new(vec![Script::ok("5 7 12\n"), Script::ok("fresh\nline\n")]);
        let r = go(&s, json!({"source": "mysql-error", "position": pos(9000)})).await;
        assert!(r.rotated);
        assert_eq!(r.lines, ["fresh", "line"]);
        assert_eq!(r.position.unwrap().offset, 11);
    }

    #[tokio::test]
    async fn absurd_offset_from_the_frontend_cannot_overflow_or_read_ahead() {
        let s = Script::new(vec![Script::ok("5 7 40\n"), Script::ok("a\n")]);
        let r = go(
            &s,
            json!({"source": "nginx-error", "position": pos(u64::MAX)}),
        )
        .await;
        assert!(r.rotated);
        assert_eq!(s.seen()[1].1[1], "+1");
    }

    #[tokio::test]
    async fn more_than_256_kib_pending_reads_the_last_256_kib_and_counts_skipped() {
        let size = 1000 + READ_LIMIT + 5000;
        // The chunk starts mid-line; the first line is dropped.
        let chunk = "tial line\nfull one\nfull two\n";
        let s = Script::new(vec![
            Script::ok(&format!("5 7 {size}\n")),
            Script::ok(chunk),
        ]);
        let r = go(&s, json!({"source": "nginx-error", "position": pos(1000)})).await;
        assert_eq!(r.skipped_bytes, 5000);
        assert_eq!(r.lines, ["full one", "full two"]);
        assert_eq!(s.seen()[1].1[..2], ["-c", "262144"]);
        // offset = start of chunk + bytes consumed
        assert_eq!(r.position.unwrap().offset, 1000 + 5000 + chunk.len() as u64);
        assert!(r.limitations.iter().any(|l| l.contains("5000 bytes")));
    }

    #[test]
    fn partial_lines_are_dropped_or_held() {
        assert_eq!(split_chunk("ab\ncd\n", false, true), ("ab\ncd\n", 6));
        assert_eq!(split_chunk("tial\nok\n", true, true), ("ok\n", 8));
        assert_eq!(split_chunk("no newline at all", true, true), ("", 17));
        // A last line still being written waits for the next read.
        assert_eq!(split_chunk("ab\ncd", false, true), ("ab\n", 3));
        assert_eq!(split_chunk("only partial", false, true), ("", 0));
        assert_eq!(split_chunk("tial\npart", true, true), ("", 5));
        // Not held when the output was cut by the executor.
        assert_eq!(split_chunk("ab\ncd", false, false), ("ab\ncd", 5));
    }

    #[tokio::test]
    async fn a_line_being_written_is_held_back_and_the_offset_stops_before_it() {
        let s = Script::new(vec![Script::ok("5 7 1013\n"), Script::ok("done\npart")]);
        let r = go(&s, json!({"source": "nginx-error", "position": pos(1000)})).await;
        assert_eq!(r.lines, ["done"]);
        assert_eq!(r.position.unwrap().offset, 1005);
    }

    #[tokio::test]
    async fn offset_never_passes_the_size_seen_by_stat() {
        // File grew after stat: more bytes come back than stat showed.
        let s = Script::new(vec![Script::ok("5 7 1004\n"), Script::ok("a\nb\nc\n")]);
        let r = go(&s, json!({"source": "nginx-error", "position": pos(1000)})).await;
        assert_eq!(r.position.unwrap().offset, 1004);
    }

    #[tokio::test]
    async fn long_lines_are_cut_and_flagged() {
        let long = format!("{}\n", "x".repeat(600));
        let s = Script::new(vec![Script::ok("5 7 601\n"), Script::ok(&long)]);
        let r = go(&s, json!({"source": "nginx-error"})).await;
        assert!(r.truncated && r.lines[0].chars().count() == 512);
    }

    #[tokio::test]
    async fn permission_denied_or_missing_is_unavailable_and_never_escalates() {
        for err in [
            "stat: cannot statx '/var/log/nginx/error.log': Permission denied\n",
            "stat: cannot statx '/var/log/nginx/error.log': No such file or directory\n",
        ] {
            let s = Script::new(vec![Script::fail(1, err)]);
            let r = go(&s, json!({"source": "nginx-error"})).await;
            assert!(!r.available);
            assert_eq!(r.message.as_deref(), Some("not readable by the SSH user"));
            assert!(r.hint.unwrap().contains("adm"));
            assert!(s.all_user());
        }
        // stat works but tail is refused.
        let s = Script::new(vec![
            Script::ok("5 7 10\n"),
            Script::fail(1, "tail: cannot open '/x' for reading: Permission denied\n"),
        ]);
        let r = go(&s, json!({"source": "nginx-error"})).await;
        assert!(!r.available && r.message.as_deref() == Some(NOT_READABLE));
    }

    #[tokio::test]
    async fn hostile_args_run_nothing() {
        let s = Script::new(vec![]);
        let cancel = CancelToken::new();
        let ctx = ossiframe_core::OperationContext {
            exec: &s,
            cancel: &cancel,
            observed_at: String::new(),
        };
        use ossiframe_core::Module;
        for a in [
            json!({"source": "../../etc/passwd"}),
            json!({"source": "nginx-error", "lines": 0}),
            json!({"source": "nginx-error", "lines": 1001}),
        ] {
            let e = crate::LinuxLogs.run("file", a, &ctx).await.unwrap_err();
            assert!(matches!(e, OperationError::InvalidArguments(_)));
        }
        assert!(s.seen().is_empty());
    }
}
