//! The `processes` operation: `ps -eo pid,user,etimes,times,rss,comm --no-headers`.
//!
//! In procps-ng, `etimes` is the elapsed time since the process started, in
//! seconds, and `times` is its cumulative CPU time in seconds. `rss` is in KiB.
//!
//! Identity of a process across polls: a pid alone is not enough because pids
//! are reused. The caller derives `start = observedAt - etimes` and treats a
//! pid whose start moved as a different process.
use crate::{next_token, run_command};
use ossiframe_core::{CancelToken, Executor, OperationError};
use serde::Serialize;
/// At most this many lines are parsed.
pub const MAX_PROCESSES: usize = 500;
const MAX_LINE: usize = 1024;
const MAX_COMM: usize = 64;
const PS_ARGS: [&str; 3] = ["-eo", "pid,user,etimes,times,rss,comm", "--no-headers"];
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub pid: u32,
    pub user: String,
    /// Seconds since the process started.
    pub etimes: u64,
    /// Cumulative CPU seconds.
    pub times: u64,
    pub rss_kb: u64,
    pub comm: String,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Processes {
    pub observed_at: String,
    pub processes: Vec<Process>,
    /// More than `MAX_PROCESSES` lines were present; the rest were not read.
    pub truncated: bool,
    /// Lines that did not parse.
    pub skipped: usize,
}
/// Parses by the five fixed leading columns. Everything after them is the
/// command name, kept verbatim (trimmed), so unusual characters in `comm`
/// cannot shift the numeric columns.
fn parse_line(line: &str) -> Option<Process> {
    if line.len() > MAX_LINE {
        return None;
    }
    let (pid, rest) = next_token(line)?;
    let (user, rest) = next_token(rest)?;
    let (etimes, rest) = next_token(rest)?;
    let (times, rest) = next_token(rest)?;
    let (rss, rest) = next_token(rest)?;
    let comm = rest.trim();
    if comm.is_empty() || user.len() > 64 {
        return None;
    }
    Some(Process {
        pid: pid.parse().ok()?,
        user: user.to_owned(),
        etimes: etimes.parse().ok()?,
        times: times.parse().ok()?,
        rss_kb: rss.parse().ok()?,
        comm: comm.chars().take(MAX_COMM).collect(),
    })
}
pub fn parse(observed_at: String, text: &str) -> Processes {
    let mut out = Processes {
        observed_at,
        ..Default::default()
    };
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    for line in lines.by_ref().take(MAX_PROCESSES) {
        match parse_line(line) {
            Some(p) => out.processes.push(p),
            None => out.skipped += 1,
        }
    }
    out.truncated = lines.next().is_some();
    out
}
pub async fn collect(
    exec: &dyn Executor,
    cancel: &CancelToken,
    observed_at: String,
) -> Result<Processes, OperationError> {
    let r = run_command(exec, cancel, "ps", &PS_ARGS).await?;
    if !r.exit.success() {
        return Err(OperationError::Failed("ps failed".to_owned()));
    }
    Ok(parse(observed_at, &r.stdout))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_real_shaped_rows() {
        let t = "      1 root        86400    12     11520 systemd\n   1234 www-data      300     0      4096 php-fpm8.3\n  99999 systemd+       5     1      9000 (sd-pam)\n";
        let p = parse("t".into(), t);
        assert_eq!(p.processes.len(), 3);
        assert_eq!(
            p.processes[0],
            Process {
                pid: 1,
                user: "root".into(),
                etimes: 86400,
                times: 12,
                rss_kb: 11520,
                comm: "systemd".into()
            }
        );
        assert_eq!(p.processes[2].comm, "(sd-pam)");
        assert_eq!(p.processes[2].user, "systemd+");
        assert!(!p.truncated);
        assert_eq!(p.skipped, 0);
    }
    #[test]
    fn odd_comm_does_not_shift_columns() {
        let p = parse(
            "t".into(),
            "7 u 1 2 3 my proc 9 8 7\n8 u 1 2 3 a:b/c\n9 u 1 2 3  \n",
        );
        assert_eq!(p.processes[0].comm, "my proc 9 8 7");
        assert_eq!(p.processes[0].rss_kb, 3);
        assert_eq!(p.processes[1].comm, "a:b/c");
        assert_eq!(p.skipped, 1); // empty comm
    }
    #[test]
    fn garbage_is_skipped_and_counted() {
        let p = parse(
            "t".into(),
            "x y z\n-1 u 1 2 3 c\n1 u 1.5 2 3 c\n1 u 1 2 c\n\n\u{0}\n5 u 1 2 3 ok\n",
        );
        assert_eq!(p.processes.len(), 1);
        assert_eq!(p.processes[0].pid, 5);
        assert_eq!(p.skipped, 5);
    }
    #[test]
    fn at_most_500_lines_are_parsed() {
        let t: String = (1..=600).map(|i| format!("{i} u 1 1 1 c\n")).collect();
        let p = parse("t".into(), &t);
        assert_eq!(p.processes.len(), MAX_PROCESSES);
        assert!(p.truncated);
        assert!(!parse("t".into(), &t[..t.len() / 6]).truncated);
    }
}
