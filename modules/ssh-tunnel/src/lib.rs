//! Opt-in local SSH port forwarding (ADR-0010).
//!
//! Tunnels listen on `127.0.0.1` only and forward each connection through a
//! `direct-tcpip` channel on the server's existing connection. They start and
//! stop only on the user's action. This module registers no operations, so
//! no plan, operation or AI tool can reach it. The forwarding manager itself
//! is `ossiframe_desktop::tunnels`, a public API apps can use directly.
//!
//! Forwarding is not read-only: clients used through a tunnel can change
//! remote services. The Tauri commands (feature `tauri`) live in [`commands`].
#[cfg(feature = "tauri")]
pub mod commands;
use async_trait::async_trait;
use ossiframe_core::{
    Module, ModuleId, ModuleManifest, OperationContext, OperationError, OperationInfo,
};
/// Module id. Equals the id of the UI page.
pub const MODULE_ID: &str = "ssh-tunnel";
const NO_OPERATIONS: &[OperationInfo] = &[];
/// The `ssh-tunnel` module.
pub struct SshTunnel;
#[async_trait]
impl Module for SshTunnel {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse(MODULE_ID).expect("valid module id"),
            name: "SSH tunnels".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description:
                "Local port forwarding over the SSH connection, listening on 127.0.0.1 only."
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
        assert!(SshTunnel.operations().is_empty());
        assert_eq!(SshTunnel.manifest().id.as_str(), MODULE_ID);
        assert!(SshTunnel.manifest().dependencies.is_empty());
    }
    #[test]
    fn copilot_tool_set_rejects_the_tunnel_module() {
        let registry = Registry::builder().register(SshTunnel).build().unwrap();
        assert!(registry.describe().iter().all(|(_, ops)| ops.is_empty()));
        for op in [
            "start",
            "stop",
            "list",
            "forward",
            "connect",
            "tunnel-start",
            "tunnel-list",
        ] {
            let r = ToolSet::new(&registry, vec![spec(op)]);
            assert!(
                matches!(r, Err(Error::UnknownOperation { .. })),
                "{op}: {r:?}"
            );
        }
    }
}
