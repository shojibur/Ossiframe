//! Opt-in SFTP file browser and transfers (ADR-0009).
//!
//! This is the only generic file access in Ossiframe. It is an SFTP channel
//! opened inside `ossiframe-ssh` on a server's existing connection, driven
//! only by the user's actions on the Files page. It runs as the SSH user,
//! without `sudo` or shell commands. This module registers no operations, so
//! no plan, operation or AI tool can reach it.
//!
//! The Tauri commands live in [`commands`]: read commands with the `tauri`
//! feature, write commands only with the `write` feature as well.
#[cfg(feature = "tauri")]
pub mod commands;
use async_trait::async_trait;
use ossiframe_core::{
    Module, ModuleId, ModuleManifest, OperationContext, OperationError, OperationInfo,
};
/// Module id. Equals the id of the UI page.
pub const MODULE_ID: &str = "ssh-filesystem";
const NO_OPERATIONS: &[OperationInfo] = &[];
/// The `ssh-filesystem` module.
pub struct SshFilesystem;
#[async_trait]
impl Module for SshFilesystem {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse(MODULE_ID).expect("valid module id"),
            name: "SSH filesystem".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description:
                "Browse and transfer files over SFTP on the SSH connection, as the SSH user."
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
        assert!(SshFilesystem.operations().is_empty());
        assert_eq!(SshFilesystem.manifest().id.as_str(), MODULE_ID);
        assert!(SshFilesystem.manifest().dependencies.is_empty());
    }
    #[test]
    fn copilot_tool_set_rejects_the_file_module() {
        let registry = Registry::builder().register(SshFilesystem).build().unwrap();
        assert!(registry.describe().iter().all(|(_, ops)| ops.is_empty()));
        for op in [
            "list",
            "read",
            "preview",
            "download",
            "upload",
            "write",
            "delete",
            "rename",
            "mkdir",
            "files-list",
            "files-preview",
            "sftp",
        ] {
            let r = ToolSet::new(&registry, vec![spec(op)]);
            assert!(
                matches!(r, Err(Error::UnknownOperation { .. })),
                "{op}: {r:?}"
            );
        }
    }
}
