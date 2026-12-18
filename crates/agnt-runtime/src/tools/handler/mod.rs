mod authz_gate;
pub mod builtin_tool;
mod conversion;
mod dispatch;
pub mod edit;
pub mod glob;
pub mod grep;
pub mod http;
pub mod nu;
pub mod pre_authorize;
pub mod read;
mod resolve;
pub mod skill;
pub mod tree_sitter;
mod types;

#[cfg(test)]
#[path = "../../../test/tools/handler/http.rs"]
mod http_test;

pub(crate) use agnt_kernel::ErrorRecord;
pub use conversion::{json_to_nu_value, nu_value_to_json};
pub(crate) use dispatch::LlmVisibleTools;
pub use pre_authorize::PreAuthorizeOutput;
pub use pre_authorize::pre_authorize_from_call_arguments;
pub(crate) use pre_authorize::pre_authorize_fs_tool;
pub(crate) use types::ExecutionErrorFromKind;
pub(crate) use types::IntoExecutionError;
pub use types::{McpToolRegistry, ToolErrorKind, ToolSource};

// Export authz_gate types for permission resolvers
pub(crate) use authz_gate::AuthorizationGate;
pub use authz_gate::{AuthorizationFlowContext, AuthzOutcome};

pub use resolve::is_builtin_tool_name;
pub use resolve::resolve_fs_path;
