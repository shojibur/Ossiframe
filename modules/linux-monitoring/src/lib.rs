//! Read-only Linux metrics sampling from predefined commands.
//!
//! Operations `sample` and `processes` take no arguments, run as the login
//! user and return raw counters. Rates are computed by the caller from deltas.
//! This crate depends only on `ossiframe-core`.
pub mod processes;
pub mod sample;
use async_trait::async_trait;
use ossiframe_core::{
    CancelToken, CommandSpec, ExecError, ExecResult, Executor, Module, ModuleId, ModuleManifest,
    OperationContext, OperationError, OperationInfo,
};
use std::time::Duration;
/// Short on purpose: operations on one server are serialized, so a poll must
/// never hold the server long.
pub const TIMEOUT: Duration = Duration::from_secs(5);
const OPERATIONS: &[OperationInfo] = &[
    OperationInfo {
        id: "sample",
        description: "Raw counters: CPU jiffies, memory, swap, load, uptime, disk and network counters, filesystems (unprivileged, no arguments)",
    },
    OperationInfo {
        id: "processes",
        description: "Process list: pid, user, elapsed and CPU seconds, resident memory, name (unprivileged, no arguments, at most 500 rows)",
    },
];
/// Runs one fixed command as the login user.
pub(crate) async fn run_command(
    exec: &dyn Executor,
    cancel: &CancelToken,
    program: &str,
    args: &[&str],
) -> Result<ExecResult, ExecError> {
    let spec =
        CommandSpec::new(program, args, TIMEOUT).map_err(|e| ExecError::Channel(e.to_string()))?;
    exec.run(&spec, cancel).await
}
/// Splits off the next whitespace-delimited token. Returns `(token, rest)`.
pub(crate) fn next_token(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    if s.is_empty() {
        return None;
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    Some((&s[..end], &s[end..]))
}
fn encode(v: impl serde::Serialize) -> Result<serde_json::Value, OperationError> {
    serde_json::to_value(v)
        .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
}
/// The `linux-monitoring` module.
pub struct LinuxMonitoring;
#[async_trait]
impl Module for LinuxMonitoring {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse("linux-monitoring").expect("valid module id"),
            name: "Linux monitoring".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description: "Live CPU, memory, disk, network and process metrics".to_owned(),
            dependencies: Vec::new(),
        }
    }
    fn operations(&self) -> &'static [OperationInfo] {
        OPERATIONS
    }
    async fn run(
        &self,
        operation: &str,
        args: serde_json::Value,
        ctx: &OperationContext<'_>,
    ) -> Result<serde_json::Value, OperationError> {
        if !matches!(operation, "sample" | "processes") {
            return Err(OperationError::Failed("unknown operation".to_owned()));
        }
        if !args.is_null() {
            return Err(OperationError::InvalidArguments(format!(
                "{operation} takes no arguments"
            )));
        }
        match operation {
            "sample" => {
                encode(sample::collect(ctx.exec, ctx.cancel, ctx.observed_at.clone()).await?)
            }
            _ => encode(processes::collect(ctx.exec, ctx.cancel, ctx.observed_at.clone()).await?),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ossiframe_core::Privilege;
    use std::sync::Mutex;
    struct Unreachable;
    #[async_trait]
    impl Executor for Unreachable {
        async fn run(&self, _: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
            panic!("executor must not be reached");
        }
    }
    #[tokio::test]
    async fn non_null_args_are_rejected_before_any_command_runs() {
        let cancel = CancelToken::new();
        let ctx = OperationContext {
            exec: &Unreachable,
            cancel: &cancel,
            observed_at: String::new(),
        };
        for op in ["sample", "processes"] {
            for args in [
                serde_json::json!({}),
                serde_json::json!("x"),
                serde_json::json!(["/etc/shadow"]),
                serde_json::json!(0),
            ] {
                let err = LinuxMonitoring.run(op, args, &ctx).await.unwrap_err();
                assert!(matches!(err, OperationError::InvalidArguments(_)), "{op}");
            }
        }
    }
    struct Recorder(Mutex<Vec<CommandSpec>>);
    #[async_trait]
    impl Executor for Recorder {
        async fn run(&self, spec: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
            self.0.lock().unwrap().push(spec.clone());
            Ok(ExecResult {
                exit: ossiframe_core::ExitStatus::Code(0),
                stdout: String::new(),
                stderr: String::new(),
                truncated: false,
            })
        }
    }
    #[tokio::test]
    async fn commands_are_unprivileged_with_short_timeouts() {
        let cancel = CancelToken::new();
        let rec = Recorder(Mutex::new(Vec::new()));
        let ctx = OperationContext {
            exec: &rec,
            cancel: &cancel,
            observed_at: String::new(),
        };
        // Empty output: both fail to parse, but the commands were issued.
        let _ = LinuxMonitoring
            .run("sample", serde_json::Value::Null, &ctx)
            .await;
        let _ = LinuxMonitoring
            .run("processes", serde_json::Value::Null, &ctx)
            .await;
        let seen = rec.0.lock().unwrap();
        let programs: Vec<&str> = seen.iter().map(|s| s.program()).collect();
        assert!(programs.contains(&"cat") && programs.contains(&"df") && programs.contains(&"ps"));
        for s in seen.iter() {
            assert_eq!(s.privilege(), Privilege::User);
            assert!(s.timeout() <= Duration::from_secs(5));
        }
    }
    #[test]
    fn manifest_lists_both_operations() {
        let m = LinuxMonitoring.manifest();
        assert_eq!(m.id.as_str(), "linux-monitoring");
        assert!(m.dependencies.is_empty());
        let ids: Vec<_> = LinuxMonitoring.operations().iter().map(|o| o.id).collect();
        assert_eq!(ids, ["sample", "processes"]);
    }
    #[test]
    fn next_token_splits() {
        assert_eq!(next_token("  a  b c"), Some(("a", "  b c")));
        assert_eq!(next_token("   "), None);
    }
}
