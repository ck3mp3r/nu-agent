pub use agnt_kernel::PermissionDecision;
use agnt_kernel::ToolCall;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRequestContext {
    /// The call the gate saw: its name, its raw arguments and its source, with
    /// the id derived from the first two. Every label a surface prints comes
    /// from this value; nothing rendered rides here.
    pub call: ToolCall,
    pub mode: Option<String>,
    pub matched_rule_identity: String,
    pub scope: String,
    pub target_field: Option<String>,
    pub pattern: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionDecisionSubmission {
    pub request_id: String,
    pub decision: PermissionDecision,
}
