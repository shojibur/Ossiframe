//! Opt-in interactive SSH terminal (ADR-0008).
//!
//! The terminal is the only generic shell in Ossiframe. It is a PTY channel
//! opened inside `ossiframe-ssh` on a server's existing connection and driven
//! only by the user's keystrokes and pastes in the terminal view. This module
//! registers no operations, so no plan, operation or AI tool can reach it.
//! The Tauri commands (feature `tauri`) live in [`commands`].
#[cfg(feature = "tauri")]
pub mod commands;

use async_trait::async_trait;
use ossiframe_core::{
    Module, ModuleId, ModuleManifest, OperationContext, OperationError, OperationInfo,
};

/// Module id. Equals the id of the UI page.
pub const MODULE_ID: &str = "ssh-terminal";

const NO_OPERATIONS: &[OperationInfo] = &[];

/// The `ssh-terminal` module.
pub struct SshTerminal;

#[async_trait]
impl Module for SshTerminal {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse(MODULE_ID).expect("valid module id"),
            name: "SSH terminal".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description:
                "Interactive terminal on the SSH connection. Commands run directly as the SSH user."
                    .to_owned(),
            dependencies: Vec::new(),
        }
    }

    fn operations(&self) -> &'static [OperationInfo] {
        NO_OPERATIONS
    }

    async fn run(
        &self,
        operation: &str,
        _args: serde_json::Value,
        _ctx: &OperationContext<'_>,
    ) -> Result<serde_json::Value, OperationError> {
        Err(OperationError::InvalidArguments(format!(
            "unknown operation: {operation}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ossiframe_core::Registry;
    use ossiframe_mod_ai_assistant::tools::{Error, ToolSet, ToolSpec};
    use serde_json::json;

    fn spec(operation: &'static str) -> ToolSpec {
        ToolSpec {
            module: MODULE_ID,
            operation,
            sensitive: false,
            params: json!({ "type": "object" }),
        }
    }

    #[test]
    fn module_registers_zero_operations() {
        assert!(SshTerminal.operations().is_empty());
        assert_eq!(SshTerminal.manifest().id.as_str(), MODULE_ID);
        assert!(SshTerminal.manifest().dependencies.is_empty());
    }

    #[test]
    fn copilot_tool_set_rejects_the_terminal() {
        let registry = Registry::builder().register(SshTerminal).build().unwrap();
        assert!(registry.describe().iter().all(|(_, ops)| ops.is_empty()));
        // Every name a caller could try: the command names, and common words.
        for op in [
            "open",
            "write",
            "run",
            "exec",
            "shell",
            "terminal",
            "terminal-open",
            "terminal-write",
            "terminal-list",
        ] {
            let r = ToolSet::new(&registry, vec![spec(op)]);
            assert!(
                matches!(r, Err(Error::UnknownOperation { .. })),
                "{op}: {r:?}"
            );
        }
    }
}
