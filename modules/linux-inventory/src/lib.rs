//! Read-only Linux server inventory built from predefined commands.
//!
//! This crate depends only on `ossiframe-core`.
pub mod diagnostics;
mod inventory;
pub mod parse;
pub mod services;
pub mod sockets;
pub mod software;
pub use inventory::*;

use async_trait::async_trait;
use ossiframe_core::{
    Module, ModuleId, ModuleManifest, OperationContext, OperationError, OperationInfo,
};

const OPERATIONS: &[OperationInfo] = &[
    OperationInfo {
        id: "server-info",
        description: "Hostname, OS, kernel, CPU, memory and root disk usage",
    },
    OperationInfo {
        id: "services",
        description: "systemd services: installed, loaded, active and enablement state",
    },
    OperationInfo {
        id: "listening-sockets",
        description: "TCP and UDP listening sockets with binding class and visible process",
    },
    OperationInfo {
        id: "software",
        description: "Server software known to the dpkg package database",
    },
    OperationInfo {
        id: "service-status",
        description: "State of one systemd unit: load, active, sub state, last result, restarts, timestamps (unprivileged). Args: unit",
    },
    OperationInfo {
        id: "service-logs",
        description: "Recent journal lines of one systemd unit (unprivileged; may be unavailable without permission; may contain sensitive data). Args: unit, lines 1-200",
    },
    OperationInfo {
        id: "nginx-error-log",
        description: "Last lines of /var/log/nginx/error.log (unprivileged; may be unavailable without permission; may contain sensitive data). Args: lines 1-200",
    },
    OperationInfo {
        id: "http-check",
        description: "HTTP status and response headers (no body, no credential headers) from http://127.0.0.1/ on the server with the given Host header. Args: host (domain name)",
    },
];

fn encode(v: impl serde::Serialize) -> Result<serde_json::Value, OperationError> {
    serde_json::to_value(v)
        .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
}

/// The `linux-inventory` module. Its only operation, `server-info`, takes no
/// arguments and runs the predefined read-only probes.
pub struct LinuxInventory;

#[async_trait]
impl Module for LinuxInventory {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse("linux-inventory").expect("valid module id"),
            name: "Linux inventory".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description: "Read-only Linux server inventory".to_owned(),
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
        match operation {
            "server-info" => {
                if !args.is_null() {
                    return Err(OperationError::InvalidArguments(
                        "server-info takes no arguments".to_owned(),
                    ));
                }
                let info = collect(ctx.exec, ctx.cancel, ctx.observed_at.clone()).await?;
                serde_json::to_value(info)
                    .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
            }
            "services" => {
                if !args.is_null() {
                    return Err(OperationError::InvalidArguments(
                        "services takes no arguments".to_owned(),
                    ));
                }
                let info = services::collect(ctx.exec, ctx.cancel, ctx.observed_at.clone()).await?;
                serde_json::to_value(info)
                    .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
            }
            "listening-sockets" => {
                if !args.is_null() {
                    return Err(OperationError::InvalidArguments(
                        "listening-sockets takes no arguments".to_owned(),
                    ));
                }
                let info = sockets::collect(ctx.exec, ctx.cancel, ctx.observed_at.clone()).await?;
                serde_json::to_value(info)
                    .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
            }
            "software" => {
                if !args.is_null() {
                    return Err(OperationError::InvalidArguments(
                        "software takes no arguments".to_owned(),
                    ));
                }
                let info = software::collect(ctx.exec, ctx.cancel, ctx.observed_at.clone()).await?;
                serde_json::to_value(info)
                    .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
            }
            "service-status" => {
                let unit =
                    diagnostics::status_args(args).map_err(OperationError::InvalidArguments)?;
                let info = diagnostics::service_status(
                    ctx.exec,
                    ctx.cancel,
                    ctx.observed_at.clone(),
                    unit,
                )
                .await?;
                encode(info)
            }
            "service-logs" => {
                let (unit, lines) =
                    diagnostics::logs_args(args).map_err(OperationError::InvalidArguments)?;
                let info = diagnostics::service_logs(
                    ctx.exec,
                    ctx.cancel,
                    ctx.observed_at.clone(),
                    unit,
                    lines,
                )
                .await?;
                encode(info)
            }
            "nginx-error-log" => {
                let lines =
                    diagnostics::nginx_args(args).map_err(OperationError::InvalidArguments)?;
                let info = diagnostics::nginx_error_log(
                    ctx.exec,
                    ctx.cancel,
                    ctx.observed_at.clone(),
                    lines,
                )
                .await?;
                encode(info)
            }
            "http-check" => {
                let host =
                    diagnostics::http_args(args).map_err(OperationError::InvalidArguments)?;
                let info =
                    diagnostics::http_check(ctx.exec, ctx.cancel, ctx.observed_at.clone(), host)
                        .await?;
                encode(info)
            }
            _ => Err(OperationError::Failed("unknown operation".to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossiframe_core::{CancelToken, CommandSpec, ExecError, ExecResult, Executor};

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
        for op in ["server-info", "services", "listening-sockets", "software"] {
            for args in [serde_json::json!({}), serde_json::json!("x")] {
                let err = LinuxInventory.run(op, args, &ctx).await.unwrap_err();
                assert!(matches!(err, OperationError::InvalidArguments(_)));
            }
        }
    }

    #[tokio::test]
    async fn new_operations_reject_bad_args_before_any_command_runs() {
        let cancel = CancelToken::new();
        let ctx = OperationContext {
            exec: &Unreachable,
            cancel: &cancel,
            observed_at: String::new(),
        };
        let cases = [
            ("service-status", serde_json::Value::Null),
            ("service-status", serde_json::json!({"unit": "a b"})),
            (
                "service-status",
                serde_json::json!({"unit": "../x.service"}),
            ),
            (
                "service-logs",
                serde_json::json!({"unit": "ssh", "lines": 0}),
            ),
            (
                "service-logs",
                serde_json::json!({"unit": "-ssh", "lines": 5}),
            ),
            ("nginx-error-log", serde_json::json!({"lines": "5"})),
            ("nginx-error-log", serde_json::json!({"lines": 201})),
            ("http-check", serde_json::json!({"host": "localhost"})),
            ("http-check", serde_json::json!({"host": "a.com", "x": 1})),
        ];
        for (op, args) in cases {
            let err = LinuxInventory.run(op, args, &ctx).await.unwrap_err();
            assert!(matches!(err, OperationError::InvalidArguments(_)), "{op}");
        }
    }

    #[test]
    fn manifest_has_one_operation_and_no_dependencies() {
        let m = LinuxInventory.manifest();
        assert_eq!(m.id.as_str(), "linux-inventory");
        assert!(m.dependencies.is_empty());
        assert_eq!(LinuxInventory.operations()[0].id, "server-info");
    }
}
