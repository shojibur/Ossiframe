//! Bring-your-own-key AI copilot: tool allowlist, context bundles, redaction,
//! provider clients (Anthropic Messages, OpenAI Responses, Amazon Bedrock Converse) and a bounded
//! tool-call loop. Depends only on `ossiframe-core`.
//!
//! The module registers no operations. It never reaches a server itself: the
//! loop calls an injected [`agent::ToolRunner`], and only for tools the app
//! listed explicitly in a [`tools::ToolSet`].
pub mod agent;
#[cfg(feature = "tauri")]
pub mod commands;
pub mod context;
pub mod provider;
pub mod redact;
pub mod tools;
use async_trait::async_trait;
use ossiframe_core::{
    Module, ModuleId, ModuleManifest, OperationContext, OperationError, OperationInfo,
};
/// Module id. A [`tools::ToolSet`] refuses to expose this module's own operations.
pub const MODULE_ID: &str = "ai-assistant";
const NO_OPERATIONS: &[OperationInfo] = &[];
/// The `ai-assistant` module.
pub struct AiAssistant;
#[async_trait]
impl Module for AiAssistant {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest {
            id: ModuleId::parse(MODULE_ID).expect("valid module id"),
            name: "AI assistant".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            description: "Optional bring-your-own-key AI copilot (read-only)".to_owned(),
            // The ready-made tool specs target linux-inventory, so apps that
            // select this module get it too.
            dependencies: vec![ModuleId::parse("linux-inventory").expect("valid module id")],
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
/// Cuts `s` to at most `max` bytes on a char boundary.
pub(crate) fn cut_str(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
#[cfg(test)]
pub(crate) mod testutil {
    use super::*;
    use ossiframe_core::Registry;
    /// A fake `linux-inventory` with a few operations.
    pub struct FakeInventory;
    const OPS: &[OperationInfo] = &[
        OperationInfo {
            id: "server-info",
            description: "Server info",
        },
        OperationInfo {
            id: "services",
            description: "Services",
        },
        OperationInfo {
            id: "service-logs",
            description: "Service logs",
        },
        OperationInfo {
            id: "unlisted-op",
            description: "Registered but never a tool",
        },
    ];
    #[async_trait]
    impl Module for FakeInventory {
        fn manifest(&self) -> ModuleManifest {
            ModuleManifest {
                id: ModuleId::parse("linux-inventory").unwrap(),
                name: "x".into(),
                version: "0".into(),
                description: "x".into(),
                dependencies: Vec::new(),
            }
        }
        fn operations(&self) -> &'static [OperationInfo] {
            OPS
        }
        async fn run(
            &self,
            _: &str,
            _: serde_json::Value,
            _: &OperationContext<'_>,
        ) -> Result<serde_json::Value, OperationError> {
            Ok(serde_json::Value::Null)
        }
    }
    pub fn registry() -> Registry {
        Registry::builder()
            .register(FakeInventory)
            .register(AiAssistant)
            .build()
            .unwrap()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn module_registers_zero_operations() {
        assert!(AiAssistant.operations().is_empty());
        assert_eq!(AiAssistant.manifest().id.as_str(), MODULE_ID);
        let deps = AiAssistant.manifest().dependencies;
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].as_str(), "linux-inventory");
    }
    #[test]
    fn cut_str_respects_char_boundaries() {
        assert_eq!(cut_str("aéb", 2), "a");
        assert_eq!(cut_str("abc", 10), "abc");
    }
}
