//! Read-only log reading for Linux servers: the systemd journal with a cursor
//! and fixed log files with a byte offset. Every command runs as the login
//! user; a log that cannot be read is reported as unavailable, never read
//! through `sudo`.
//!
//! Logs may contain sensitive data. The module never stores or sends them
//! anywhere; the UI shows them as plain text.
#[cfg(feature = "tauri")]
pub mod commands;
mod common;
pub mod file;
pub mod journal;
#[cfg(test)]
mod testutil;

use async_trait::async_trait;
use ossiframe_core::{
    Module, ModuleId, ModuleManifest, OperationContext, OperationError, OperationInfo,
};

const OPERATIONS: &[OperationInfo] = &[
    OperationInfo {
        id: "journal",
        description: "Lines from the systemd journal with optional unit, priority, time range, search text and cursor (unprivileged; may be unavailable without permission; may contain sensitive data). Args: lines 1-1000, unit, priority 0-7, since 15m|1h|6h|24h|7d, grep, cursor",
    },
    OperationInfo {
        id: "file",
        description: "Lines from a fixed log file (nginx-access, nginx-error, php-fpm, mysql-error), with rotation-aware offset tailing (unprivileged; may be unavailable without permission; may contain sensitive data). Args: source, lines 1-1000, position",
    },
];

fn encode(v: impl serde::Serialize) -> Result<serde_json::Value, OperationError> {
    serde_json::to_value(v)
        .map_err(|_| OperationError::Failed("could not encode result".to_owned()))
}

/// The `linux-logs` module.
pub struct LinuxLogs;

#[async_trait]
impl Module for LinuxLogs {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse("linux-logs").expect("valid module id"),
            name: "Linux logs".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description: "Read-only journal and log file reads with live tail".to_owned(),
            // Reuses linux-inventory's unit validation and log line parsing.
            dependencies: vec![ModuleId::parse("linux-inventory").expect("valid module id")],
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
            "journal" => {
                let q = journal::parse_args(args).map_err(OperationError::InvalidArguments)?;
                encode(journal::journal(ctx.exec, ctx.cancel, ctx.observed_at.clone(), q).await?)
            }
            "file" => {
                let q = file::parse_args(args).map_err(OperationError::InvalidArguments)?;
                encode(file::file(ctx.exec, ctx.cancel, ctx.observed_at.clone(), q).await?)
            }
            _ => Err(OperationError::Failed("unknown operation".to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_and_operations() {
        let m = LinuxLogs.manifest();
        assert_eq!(m.id.as_str(), "linux-logs");
        let deps: Vec<_> = m.dependencies.iter().map(|d| d.as_str()).collect();
        assert_eq!(deps, ["linux-inventory"]);
        let ids: Vec<_> = LinuxLogs.operations().iter().map(|o| o.id).collect();
        assert_eq!(ids, ["journal", "file"]);
    }
}
