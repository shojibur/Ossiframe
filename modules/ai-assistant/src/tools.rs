//! The tool allowlist. Nothing is a tool by default: the app passes explicit
//! [`ToolSpec`]s, and [`ToolSet::new`] checks each against the registry.
use crate::MODULE_ID;
use ossiframe_core::{ModuleId, OperationId, Registry};
use serde_json::{Value, json};
use std::fmt;
/// Longest tool name both providers accept.
pub const MAX_TOOL_NAME: usize = 64;
/// One allowed `(module, operation)` pair with its argument schema.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub module: &'static str,
    pub operation: &'static str,
    /// Log tools: offered only when the user allowed logs.
    pub sensitive: bool,
    /// JSON schema object for the arguments.
    pub params: Value,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The spec names a module or operation that is not registered, or is not a valid id.
    UnknownOperation {
        module: String,
        operation: String,
    },
    Duplicate(String),
    /// The assistant never exposes its own module.
    SelfTool,
    BadName(String),
    BadSchema(String),
    /// A model asked for a name that is not in the set.
    UnknownTool(String),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownOperation { module, operation } => {
                write!(f, "'{module}/{operation}' is not a registered operation")
            }
            Error::Duplicate(n) => write!(f, "tool '{n}' is listed more than once"),
            Error::SelfTool => write!(f, "the {MODULE_ID} module cannot be a tool"),
            Error::BadName(n) => write!(f, "tool name '{n}' is not valid"),
            Error::BadSchema(n) => write!(f, "tool '{n}' needs an object schema"),
            Error::UnknownTool(n) => write!(f, "unknown tool '{n}'"),
        }
    }
}
impl std::error::Error for Error {}
/// A checked tool.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    spec: ToolSpec,
    name: String,
    description: &'static str,
}
impl Tool {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn module(&self) -> &'static str {
        self.spec.module
    }
    pub fn operation(&self) -> &'static str {
        self.spec.operation
    }
    pub fn description(&self) -> &'static str {
        self.description
    }
    pub fn params(&self) -> &Value {
        &self.spec.params
    }
    pub fn sensitive(&self) -> bool {
        self.spec.sensitive
    }
}
/// `<module>__<operation>` with `-` replaced by `_`.
pub fn tool_name(module: &str, operation: &str) -> String {
    format!(
        "{}__{}",
        module.replace('-', "_"),
        operation.replace('-', "_")
    )
}
#[derive(Debug, Clone)]
pub struct ToolSet {
    tools: Vec<Tool>,
}
impl ToolSet {
    /// Checks every spec against `registry`. Rejects unknown operations,
    /// duplicates, bad names and this module's own operations.
    pub fn new(registry: &Registry, specs: Vec<ToolSpec>) -> Result<ToolSet, Error> {
        let described = registry.describe();
        let mut tools: Vec<Tool> = Vec::new();
        for spec in specs {
            let unknown = || Error::UnknownOperation {
                module: spec.module.to_owned(),
                operation: spec.operation.to_owned(),
            };
            if spec.module == MODULE_ID {
                return Err(Error::SelfTool);
            }
            let module = ModuleId::parse(spec.module).map_err(|_| unknown())?;
            let op = OperationId::parse(spec.operation).map_err(|_| unknown())?;
            if !registry.has_operation(&module, &op) {
                return Err(unknown());
            }
            let description = described
                .iter()
                .find(|(m, _)| m.id == module)
                .and_then(|(_, ops)| ops.iter().find(|o| o.id == spec.operation))
                .map(|o| o.description)
                .ok_or_else(unknown)?;
            let name = tool_name(spec.module, spec.operation);
            if name.len() > MAX_TOOL_NAME
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            {
                return Err(Error::BadName(name));
            }
            if !spec.params.is_object() {
                return Err(Error::BadSchema(name));
            }
            if tools.iter().any(|t| t.name == name) {
                return Err(Error::Duplicate(name));
            }
            tools.push(Tool {
                spec,
                name,
                description,
            });
        }
        Ok(ToolSet { tools })
    }
    pub fn len(&self) -> usize {
        self.tools.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
    /// Reverse lookup by provider-visible name.
    pub fn resolve(&self, name: &str) -> Result<&Tool, Error> {
        self.tools
            .iter()
            .find(|t| t.name == name)
            .ok_or_else(|| Error::UnknownTool(name.chars().take(MAX_TOOL_NAME).collect()))
    }
    /// Tools sent to the provider. Sensitive (log) tools only with `allow_logs`.
    pub fn offered(&self, allow_logs: bool) -> Vec<&Tool> {
        self.tools
            .iter()
            .filter(|t| allow_logs || !t.sensitive())
            .collect()
    }
}
/// Schema for a tool without arguments.
pub fn no_args() -> Value {
    json!({"type": "object", "properties": {}, "additionalProperties": false})
}
fn spec(module: &'static str, operation: &'static str, sensitive: bool, params: Value) -> ToolSpec {
    ToolSpec {
        module,
        operation,
        sensitive,
        params,
    }
}
fn unit_schema() -> Value {
    json!({
        "type": "object",
        "properties": {"unit": {"type": "string", "description": "systemd unit name, for example nginx.service"}},
        "required": ["unit"],
        "additionalProperties": false
    })
}
fn lines_schema(with_unit: bool) -> Value {
    let mut props = serde_json::Map::new();
    let mut required = Vec::new();
    if with_unit {
        props.insert("unit".into(), json!({"type": "string"}));
        required.push("unit");
    }
    props.insert(
        "lines".into(),
        json!({"type": "integer", "minimum": 1, "maximum": 200}),
    );
    required.push("lines");
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}
/// Ready-made specs for `linux-inventory`. Data only: the app decides which to pass.
pub mod inventory {
    use super::*;
    pub const MODULE: &str = "linux-inventory";
    pub fn server_info() -> ToolSpec {
        spec(MODULE, "server-info", false, no_args())
    }
    pub fn services() -> ToolSpec {
        spec(MODULE, "services", false, no_args())
    }
    pub fn listening_sockets() -> ToolSpec {
        spec(MODULE, "listening-sockets", false, no_args())
    }
    pub fn software() -> ToolSpec {
        spec(MODULE, "software", false, no_args())
    }
    pub fn service_status() -> ToolSpec {
        spec(MODULE, "service-status", false, unit_schema())
    }
    /// Sensitive: journal lines.
    pub fn service_logs() -> ToolSpec {
        spec(MODULE, "service-logs", true, lines_schema(true))
    }
    /// Sensitive: NGINX error log lines.
    pub fn nginx_error_log() -> ToolSpec {
        spec(MODULE, "nginx-error-log", true, lines_schema(false))
    }
    pub fn http_check() -> ToolSpec {
        spec(
            MODULE,
            "http-check",
            false,
            json!({
                "type": "object",
                "properties": {"host": {"type": "string", "description": "domain name used as the Host header"}},
                "required": ["host"],
                "additionalProperties": false
            }),
        )
    }
    /// All eight, in a fixed order.
    pub fn all() -> Vec<ToolSpec> {
        vec![
            server_info(),
            services(),
            listening_sockets(),
            software(),
            service_status(),
            service_logs(),
            nginx_error_log(),
            http_check(),
        ]
    }
}
/// Ready-made no-argument specs for the `linux-audit` steps.
pub mod audit {
    use super::*;
    pub const MODULE: &str = "linux-audit";
    /// Operation ids of `linux-audit`, in scan order.
    pub const STEPS: [&str; 8] = [
        "resources",
        "services",
        "network",
        "software",
        "ssh",
        "firewall",
        "updates",
        "certificates",
    ];
    pub fn all() -> Vec<ToolSpec> {
        STEPS
            .iter()
            .map(|s| spec(MODULE, s, false, no_args()))
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::registry;
    fn s(op: &'static str, sensitive: bool) -> ToolSpec {
        spec("linux-inventory", op, sensitive, no_args())
    }
    #[test]
    fn unlisted_registered_operation_is_not_a_tool() {
        let set = ToolSet::new(&registry(), vec![s("server-info", false)]).unwrap();
        assert!(set.resolve("linux_inventory__unlisted_op").is_err());
        assert_eq!(set.len(), 1);
    }
    #[test]
    fn rejects_unknown_duplicate_and_self() {
        let r = registry();
        assert!(matches!(
            ToolSet::new(&r, vec![s("nope", false)]),
            Err(Error::UnknownOperation { .. })
        ));
        assert!(matches!(
            ToolSet::new(&r, vec![s("services", false), s("services", false)]),
            Err(Error::Duplicate(_))
        ));
        let own = spec(MODULE_ID, "x", false, no_args());
        assert_eq!(ToolSet::new(&r, vec![own]).unwrap_err(), Error::SelfTool);
        let bad = spec("linux-inventory", "services", false, json!("x"));
        assert!(matches!(
            ToolSet::new(&r, vec![bad]),
            Err(Error::BadSchema(_))
        ));
    }
    #[test]
    fn name_round_trip_and_description() {
        let set = ToolSet::new(&registry(), vec![s("service-logs", true)]).unwrap();
        let t = set.resolve("linux_inventory__service_logs").unwrap();
        assert_eq!(
            (t.module(), t.operation()),
            ("linux-inventory", "service-logs")
        );
        assert_eq!(t.description(), "Service logs");
        assert!(t.name().len() <= MAX_TOOL_NAME);
        assert_eq!(
            set.resolve("nope").unwrap_err(),
            Error::UnknownTool("nope".into())
        );
    }
    #[test]
    fn sensitive_tools_hidden_without_allow_logs() {
        let set = ToolSet::new(
            &registry(),
            vec![s("server-info", false), s("service-logs", true)],
        )
        .unwrap();
        assert_eq!(set.offered(false).len(), 1);
        assert_eq!(set.offered(true).len(), 2);
    }
    #[test]
    fn ready_made_specs_have_object_schemas() {
        for spec in inventory::all().into_iter().chain(audit::all()) {
            assert!(spec.params.is_object());
        }
        assert!(inventory::service_logs().sensitive);
        assert!(inventory::nginx_error_log().sensitive);
        assert!(!inventory::http_check().sensitive);
    }
}
