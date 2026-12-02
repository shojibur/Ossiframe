//! Shared helpers: running one bounded command and cleaning output lines.
use ossiframe_core::{CancelToken, CommandSpec, ExecError, ExecResult, Executor, OperationError};
use ossiframe_mod_linux_inventory::diagnostics::MAX_LINE_CHARS;
use std::time::Duration;

/// Every command here is short so that a poll never holds the server long.
pub const COMMAND_TIMEOUT: Duration = Duration::from_secs(10);

/// Shown when a log cannot be read. The login user is never escalated.
pub const NOT_READABLE: &str = "not readable by the SSH user";
/// Added to [`NOT_READABLE`] results.
pub const ADM_HINT: &str = "On Debian and Ubuntu the `adm` group can read files in /var/log, and the `adm` or `systemd-journal` group can read the journal. Ossiframe does not use sudo here.";

/// Outcome of one command. Cancel, lost connection and refused privilege
/// are returned as errors by [`run`].
pub enum Run {
    Done(ExecResult),
    TimedOut,
}

/// Runs one command as the login user.
pub async fn run(
    exec: &dyn Executor,
    cancel: &CancelToken,
    program: &str,
    args: &[&str],
) -> Result<Run, OperationError> {
    let spec = CommandSpec::new(program, args, COMMAND_TIMEOUT)
        .map_err(|_| OperationError::Failed("could not build the command".to_owned()))?;
    match exec.run(&spec, cancel).await {
        Ok(r) => Ok(Run::Done(r)),
        Err(ExecError::Timeout) => Ok(Run::TimedOut),
        Err(ExecError::Channel(_)) => Err(OperationError::Failed(
            "the command could not be run".to_owned(),
        )),
        Err(e) => Err(e.into()),
    }
}

pub const TIMED_OUT: &str = "timed out; the command may still be running on the server";

/// First stderr line, without control characters, at most 200 characters.
pub fn first_line(s: &str) -> String {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect()
}

pub fn is_permission_error(stderr: &str) -> bool {
    let l = stderr.to_ascii_lowercase();
    l.contains("permission denied") || l.contains("no such file") || l.contains("not permitted")
}

/// One cleaned line (tabs to spaces, other control characters removed) and
/// whether it was cut at [`MAX_LINE_CHARS`].
pub fn clean_line(raw: &str) -> (String, bool) {
    let mut cut = false;
    let mut out = String::new();
    let mut n = 0usize;
    for c in raw.chars() {
        let c = if c == '\t' { ' ' } else { c };
        if c.is_control() {
            continue;
        }
        if n == MAX_LINE_CHARS {
            cut = true;
            break;
        }
        out.push(c);
        n += 1;
    }
    (out, cut)
}

/// Non-empty cleaned lines. The flag is true when any line was cut.
pub fn clean_lines<'a>(lines: impl Iterator<Item = &'a str>) -> (Vec<String>, bool) {
    let mut cut = false;
    let mut out = Vec::new();
    for raw in lines {
        if raw.trim().is_empty() {
            continue;
        }
        let (l, c) = clean_line(raw);
        cut |= c;
        if !l.trim().is_empty() {
            out.push(l);
        }
    }
    (out, cut)
}

/// Keeps the last `max` entries. True when entries were dropped.
pub fn keep_last(lines: &mut Vec<String>, max: usize) -> bool {
    if lines.len() <= max {
        return false;
    }
    lines.drain(..lines.len() - max);
    true
}

pub fn bad_args<T: serde::de::DeserializeOwned>(args: serde_json::Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|_| "invalid arguments".to_owned())
}
