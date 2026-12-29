//! Shared fixtures for the architecture drivers.

use std::fs;
use std::path::{Path, PathBuf};

pub type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The assertion ARCH-2, the two vocabularies stay in their own crates.
pub const ARCH_2: &str = "ARCH-2";

/// The assertion ARCH-4, one type per distinction.
pub const ARCH_4: &str = "ARCH-4";

/// The assertion ARCH-5, no test double in production source.
pub const ARCH_5: &str = "ARCH-5";

/// The assertion ARCH-8, components take channels, not the whole bus.
pub const ARCH_8: &str = "ARCH-8";

/// The assertion ARCH-6, every declared public item has a consumer.
pub const ARCH_6: &str = "ARCH-6";

/// The ARCH-6 per-crate allowance rows, one file per crate.
pub use super::baselines_arch6::ARCH_6_CRATES;

/// The ARCH-6 per-crate impl-member rows recorded so far, one file per crate.
pub use super::baselines_arch6::ARCH_6_MEMBER_CRATES;

/// The assertion ARCH-9.a, the aggregate runtime exposes no public field.
pub const ARCH_9A: &str = "ARCH-9.a";

/// The assertion ARCH-9.b, construction sits at its recorded homes.
pub const ARCH_9B: &str = "ARCH-9.b";

/// The assertion ARCH-10, no consumer names the aggregate runtime.
pub const ARCH_10: &str = "ARCH-10";

/// The assertion ARCH-11.a, a kernel identity is not publicly settable.
pub const ARCH_11A: &str = "ARCH-11.a";

/// The assertion ARCH-11.b, the kernel names no display type.
pub const ARCH_11B: &str = "ARCH-11.b";

/// The assertion ARCH-12, the kernel's dependency boundary.
pub const ARCH_12: &str = "ARCH-12";

/// The assertion ARCH-13, the surfaces hold no transcript-spacing logic.
///
/// It holds no baseline row: the tree is clean from landing, so a row would have
/// no site to record and a violation has no recording path.
pub const ARCH_13: &str = "ARCH-13";

/// The assertion ARCH-14, the nu engine crates stay inside their adapter
/// modules.
///
/// It holds no baseline row either: the allowlist is the whole statement of
/// where an engine may be named, so a new site fails the build.
pub const ARCH_14: &str = "ARCH-14";

/// The file-name marker check. It carries no ARCH number: it is a naming rule of
/// the suite, not a target assertion, and it holds no baseline row.
pub const NAMES: &str = "NAMES";

/// The type-name marker check, the twin of [`NAMES`] for type declarations. It
/// carries no ARCH number either, and it holds no baseline row.
pub const TYPES: &str = "TYPES";

/// The recorded baselines, one row per assertion.
///
/// An empty row is a property that holds everywhere in today's tree. A row that
/// is not empty is a counted defect: the assertion passes while its set of
/// violations equals the row exactly.
///
/// ARCH-11.a's row is empty: every identity field is private and adopted at
/// construction, so no record's identity can be replaced from outside.
///
/// ARCH-4's row holds every `pub enum` whose name another `pub enum` also
/// carries: six distinctions, twelve declarations. Merging any pair is a later
/// slice's claim, and its baseline entry is removed with it.
///
/// Two of those rows are ruled parallel vocabulary, not a defect: the two
/// `RenderInput` drawer types (`ui_renderer` draws 3 arms, the TUI reducer 4)
/// repeat a name and share no knowledge. Each drawer owns its own vocabulary
/// because the channel sets differ per drawer; a shared type would move one
/// drawer's knowledge into the other, and cross-surface reuse is forbidden.
///
/// ARCH-8's row is the ratchet of every production site outside the exempt
/// assembly files that takes or hands out the whole bus, and the row only ever
/// shrinks. Exempting a file removes its rows in the same change: an exempted
/// site is not a violation, so its row no longer renders.
///
/// ARCH-5's row holds the one rig test double a production source still names:
/// the `CachedProviderClient::Mock` payload, which is how the fabric injects a
/// stub provider at the LLM wire. ARCH-5 permits that mock, so the row is an
/// allowance, not a defect: the entry leaves the baseline only with its code.
pub const BASELINES: [(&str, &[&str]); 10] = [
    (ARCH_2, &[]),
    (
        ARCH_5,
        &[
            "ARCH-5 agnt-runtime/src/conversation/providers/cache.rs:20: `rig::test_utils::MockCompletionModel` is a rig test double",
        ],
    ),
    (
        ARCH_4,
        &[
            "ARCH-4 agnt-kernel/src/records.rs:445: `NoticeKind` is declared 2 times in the workspace",
            "ARCH-4 agnt-render/src/transcript/ir/mod.rs:98: `NoticeKind` is declared 2 times in the workspace",
            "ARCH-4 agnt-kernel/src/records.rs:404: `PermissionDecision` is declared 2 times in the workspace",
            "ARCH-4 agnt-runtime/src/hook/permission_resolver/mod.rs:65: `PermissionDecision` is declared 2 times in the workspace",
            "ARCH-4 agnt-tui/src/state/app_state/types.rs:39: `ToolCallStatus` is declared 2 times in the workspace",
            "ARCH-4 agnt-storage/src/services/tool_calls.rs:20: `ToolCallStatus` is declared 2 times in the workspace",
            "ARCH-4 agnt-tty/src/renderer/ui_renderer.rs:8: `RenderInput` is declared 2 times in the workspace",
            "ARCH-4 agnt-tui/src/interaction/reducer/fold.rs:22: `RenderInput` is declared 2 times in the workspace",
        ],
    ),
    (
        ARCH_8,
        &[
            "ARCH-8 agnt-acp/src/session/types.rs:67: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/conversation/compaction/compactor/cells.rs:19: `Bus` is a parameter",
            "ARCH-8 agnt-runtime/src/conversation/compaction/compactor/cells.rs:35: `Bus` is a parameter",
            "ARCH-8 agnt-runtime/src/conversation/compaction/compactor/mod.rs:57: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/conversation/contracts.rs:102: `Bus` is a return type",
            // The runtime split put the bus handle's getter and its trait
            // forwarder outside the exempt hub, where the old file-level
            // exemption had masked them. Both hand the whole bus out.
            "ARCH-8 agnt-runtime/src/conversation/runtime/accessors.rs:171: `Bus` is a return type",
            "ARCH-8 agnt-runtime/src/conversation/runtime/seams.rs:49: `Bus` is a return type",
            "ARCH-8 agnt-runtime/src/conversation/runtime_build.rs:56: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/conversation/turn/execute/prompt_config.rs:40: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/conversation/turn/execute/drain.rs:48: `Bus` is a parameter",
            "ARCH-8 agnt-runtime/src/conversation/turn/executor/core.rs:135: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/conversation/turn/proxy.rs:18: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/hook/chain/mod.rs:65: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/hook/chain/mod.rs:95: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/orchestrator/config.rs:150: `Bus` is a parameter",
            "ARCH-8 agnt-runtime/src/orchestrator/config.rs:249: `Bus` is a struct field",
            "ARCH-8 agnt-runtime/src/orchestrator/config.rs:38: `Bus` is a struct field",
            // Ruled sanctioned: `PluginHost` retains the session `Bus` so the
            // observer task folds `stream` + `lifecycle`. The host already took
            // the whole `Bus` (the parameter row below); this field is that
            // retention, not new composition-root authority.
            "ARCH-8 agnt-runtime/src/plugin/loader/construct.rs:31: `Bus` is a parameter",
            "ARCH-8 agnt-runtime/src/plugin/loader/mod.rs:110: `Bus` is a struct field",
            "ARCH-8 agnt-tui/src/interactive.rs:230: `Bus` is a parameter",
        ],
    ),
    (ARCH_11A, &[]),
    (ARCH_9A, &[]),
    (
        ARCH_9B,
        &[
            "ARCH-9.b agnt-cli/src/dispatch/a2a.rs:155: reqwest::Client::builder",
            "ARCH-9.b agnt-cli/src/main.rs:374: rustls::crypto::aws_lc_rs::default_provider::install_default",
            "ARCH-9.b agnt-plugin/src/main.rs:9: rustls::crypto::aws_lc_rs::default_provider::install_default",
            "ARCH-9.b agnt-runtime/src/config/models_cache.rs:128: reqwest::blocking::Client::new",
            "ARCH-9.b agnt-runtime/src/conversation/providers/clients.rs:25: ensure_crypto_provider",
            "ARCH-9.b agnt-runtime/src/conversation/providers/clients.rs:27: reqwest::Client::builder",
            "ARCH-9.b agnt-runtime/src/tools/handler/http.rs:63: reqwest::Client::builder",
            "ARCH-9.b agnt-runtime/src/tools/mcp/runtime/http.rs:89: ensure_crypto_provider",
            "ARCH-9.b agnt-runtime/src/tools/mcp/runtime/http.rs:90: reqwest::Client::builder",
            "ARCH-9.b agnt-runtime/src/utils/crypto.rs:11: rustls::crypto::aws_lc_rs::default_provider::install_default",
        ],
    ),
    (
        ARCH_10,
        &[
            "ARCH-10 agnt-acp/src/runtime/builder.rs:11: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/runtime/builder.rs:40: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/runtime/mod.rs:36: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/mod.rs:42: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/support.rs:33: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/support.rs:9: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/types.rs:177: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/types.rs:188: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/types.rs:15: AgentConversationRuntime",
            "ARCH-10 agnt-acp/src/session/types.rs:68: AgentConversationRuntime",
        ],
    ),
    (ARCH_11B, &[]),
    (ARCH_12, &[]),
];

/// The scratch directory fixture trees are built in, relative to this crate.
const FIXTURE_ROOT: &str = "../../tmp/architecture";

// endregion: --- Fixtures

// region:    --- Support

/// The baseline recorded for `assertion`, empty when none is.
pub fn baseline(assertion: &str) -> &'static [&'static str] {
    BASELINES
        .iter()
        .find(|(id, _)| *id == assertion)
        .map_or(&[], |(_, entries)| *entries)
}

/// An empty fixture workspace root named `name`, created fresh.
pub fn fixture_root(name: &str) -> Result<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIXTURE_ROOT)
        .join(name);
    if root.is_dir() {
        fs::remove_dir_all(&root)?;
    }
    fs::create_dir_all(&root)?;
    Ok(root)
}

/// Write `text` as the manifest of `krate` in the fixture workspace `root`.
pub fn write_manifest(root: &Path, krate: &str, text: &str) -> Result<()> {
    let dir = root.join("crates").join(krate);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("Cargo.toml"), text)?;
    Ok(())
}

/// Write `text` as the source at `relative` inside `krate`'s `src` directory in
/// the fixture workspace `root`.
pub fn write_source(root: &Path, krate: &str, relative: &str, text: &str) -> Result<()> {
    write_crate_file(root, krate, "src", relative, text)
}

/// Write `text` as the source at `relative` inside `krate`'s `test` directory in
/// the fixture workspace `root`.
///
/// The test tree is not in [`Workspace::sources`] — the census parses `src` only —
/// but a file-name check that measures every `.rs` path under `crates/` reads it.
pub fn write_test_source(root: &Path, krate: &str, relative: &str, text: &str) -> Result<()> {
    write_crate_file(root, krate, "test", relative, text)
}

/// Write `text` at `relative` inside `krate`'s `dir` in the fixture workspace.
fn write_crate_file(root: &Path, krate: &str, dir: &str, relative: &str, text: &str) -> Result<()> {
    let path = root.join("crates").join(krate).join(dir).join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)?;
    Ok(())
}

// endregion: --- Support
