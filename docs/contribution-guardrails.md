+++
title = "Contribution guardrails"
weight = 4
draft = false
template = "docs/page.html"

[extra]
toc = true
+++

This page is for contributors changing tool handling, permission UX, or TUI transcript rendering.

See also:

- [Usage: interactive permission prompt behavior](@/docs/user/usage.md#interactive-permission-prompt-behavior-tui)

## 1) Permission prompt rendering model (inline, non-modal)

- Permission ask UI is an **inline transcript card**, attached after the active tool row.
- It is **not** a global modal and must not activate dimmed modal backdrop behavior.
- Decision controls are rendered in a **sticky footer row** (outside transcript rows):
  - `a allow_once`
  - `A allow_always (session)`
  - `d deny`

Code + tests:

- Runtime injection/footer: `crates/agnt-tui/src/runtime/mod.rs`
- Permission prompt state: `crates/agnt-tui/src/state/permissions.rs`
- Tests: `crates/agnt-tui/src/runtime/test.rs`, `crates/agnt-tui/src/state/test.rs`
  - `permission_prompt_does_not_open_global_dimmed_modal_backdrop`
  - `permission_prompt_open_sets_required_status_and_presence`
  - `permission_prompt_open_scrolls_to_bottom`

## 2) Viewport invariants (R7/R8)

When permission ask is active:

1. **Required-row invariant**: a required permission prompt context line must remain selectable for viewport fitting logic.
2. **Sticky-controls invariant**: controls stay visible via reserved footer row, even with tiny/narrow viewport and heavy wrapping.
3. **Manual-scroll invariant**: user scroll override disables forced recentering jitter but preserves required-row state.
4. **Bounds invariant**: required-line fallback clamps to transcript bounds when anchors drift.

Code + tests:

- Viewport sync: `crates/agnt-tui/src/runtime/mod.rs` (`sync_transcript_viewport_lines_with_layout`)
- Scroll state: `crates/agnt-tui/src/state/mod.rs`
- Tests: `crates/agnt-tui/src/runtime/test.rs`, `crates/agnt-tui/src/state/test.rs`
  - `transcript_bottom_detection_uses_effective_viewport_after_input_chrome_and_margins`
  - `main_pane_vertical_split_has_no_overlap_or_bottom_cutoff`
  - `push_transcript_item_follows_tail_when_at_last_item`
  - `push_transcript_item_stays_put_when_scrolled_up`

## 3) ToolSource taxonomy and permission gating

Every tool call is classified into one of five `ToolSource` variants before authorization:

| Variant | Tools | Permission gating |
|---|---|---|
| `Builtin` | `read`, `skill` | **Bypasses** — read-only tools are always allowed |
| `BuiltinFs` | `edit` | **Gated** — filesystem-mutating tools go through the full permission flow |
| `Closure` | user-defined Nushell tools | **Gated** |
| `Mcp` | MCP server tools | **Gated** |
| `Unknown` | unrecognized tool names | **Gated** |

Security rationale:
- `Builtin` tools are read-only (`read`, `skill`) — they carry no filesystem mutation risk and bypassing permissions keeps overhead low for safe operations.
- `BuiltinFs` tools (`edit`) mutate the filesystem and must be subject to the same permission policy as MCP/closure tools. They are not implicitly trusted even though they are built-in.

See `crates/agnt-runtime/src/tools/handler/types.rs` (`ToolSource`) and `crates/agnt-runtime/src/tools/handler/authz_gate.rs` for the enforcement point.

## 4) Tool/authz architecture direction

Keep handler dependencies one-way:

- `dispatch` orchestrates only.
- `authz_gate` owns policy/ask/session-grant resolution.
- `pre_authorize` is side-effect free preview/context generation.
  - The `nu` tool has a pre-authorize preview: the command renders as a code block (language `nu`) in the tool entry's display slot, built from the tool-call arguments alone (cwd-free, zero side effects). The call line shows only the tool name — never the command, a timeout reading, a background, or a margin row. The preview is not a second block: the tool entry carries `preview` (the gate display) and `result` (the completion display), and the render reads one unified slot, `result.or(preview)`. The preview shows while the call is pending; the completion display takes over at completion; the preview persists when the completion carries no display. A display that carries code or diff content paints on the code surface, whose single padding row above and below sits inside the entry's own rect. The entry itself carries no blank margin rows — the frame planner owns the pair spacing. The tool row's measure rule covers every rail: any settled tool call the producer measured — plugin and MCP tools included — carries its elapsed time as one muted segment, `⏱ {measure}`. A call with a shaped line of its own is two rows whether or not a body stands under it, and so is a call that draws no body — the tool name on the first, the arrowed payload `→ {payload}` on the second, the arrow in the status-glyph column — and the measure stands on the name row after a ` · ` separator, omitted entirely when the call carries none; an identity rail carries the same bullet behind its name (`render_mermaid · ⏱ 1.2s`, or the name alone when unmeasured), and a `nu` call that names a command keeps one row with the bullet in place of the arrow (`nu · ⏱ 5ms`), its single `⏱` segment being the measure at settle and absent while pending, gated or replayed — the rail is the name line alone (`nu`) then. An anonymous call keeps one arrowed row — no name, no bullet — with any measure directly behind the arrow.
  - The `edit` preview is built from tool-call arguments plus a planned diff of the target file (no writes). A plan that would not change the file (no-op or version conflict) produces no preview — there is no diff to approve. The interactive resolver (`InteractivePermissionResolver`) populates `AskContext.pre_authorize_display` for edit and nu Builtin calls; the TTY/`NoOpAskHook` path renders nothing.
- `BuiltinKind` (`agnt-kernel`) owns builtin tool name parsing and classification; `builtin_tool` maps each kind to its tool.
- `builtin_tool` owns the builtin dispatch adapter: output truncation, and failure shaping through `types::ExecutionErrorFromKind` (the `ToolExecutionError::for_kind` constructor).
- `types` owns shared data model types.

Source:

- Facade/wiring: `crates/agnt-runtime/src/tools/handler/mod.rs`
- Submodules: `crates/agnt-runtime/src/tools/handler/{dispatch,authz_gate,pre_authorize,builtin_tool,resolve,types}.rs`
- Module contract tests: `crates/agnt-runtime/test/tools/handler/authz_gate.rs`, `dispatch.rs`

## 5) Contributor checklist: adding new tools or permission UX

Before code:

- [ ] Confirm tool source classification and ownership boundary (`dispatch` vs `builtin_tool`/`authz_gate` vs MCP); see ToolSource taxonomy table (section 3) for correct variant.
- [ ] Confirm permission DSL mapping and precedence impact (`*` -> tool -> nested field rule).
- [ ] Confirm whether pre-authorize preview is required and remains zero-write.
  - Zero-write rule for the `edit` preview: built from the tool-call arguments plus a planned diff of the target file; no file writes occur before approval. The `nu` preview is built from the tool-call arguments alone — no process spawn, no filesystem access.

During code:

- [ ] Keep handler dependency direction (no new reverse edges).
- [ ] If TUI permission UI changes, preserve inline-card + sticky-footer model.
- [ ] Preserve required-row + viewport invariants under tiny height/width + wrapped diff previews.
- [ ] Keep non-interactive `ask` fallback semantics deterministic.

Tests/docs before review:

- [ ] Add/adjust focused tests in:
  - `crates/agnt-runtime/test/tools/handler/authz_gate.rs`
  - `crates/agnt-runtime/test/tools/handler/dispatch.rs`
  - `crates/agnt-runtime/test/hook/permission_resolver.rs`
  - `crates/agnt-tui/test/runtime/test.rs`
- [ ] Update `docs/content/docs/user/usage.md` when user-visible behavior changes.
- [ ] Update this page when introducing/relaxing guardrails.

## 6) Bus channel topology and UI event dispatch
`Bus` (`crates/agnt-runtime/src/bus/hub.rs`) exposes these channels, and only these:

| Channel | Payload | Role |
|---|---|---|
| `stream` | `SessionRecord` | Ordered session record log. Publish order equals receive order; lossy under lag; no durable history. |
| `cancel` | `CancelEvent` | Cancellation requests. Never dropped. |
| `control` | `ControlCommand` | Commands addressed to the loop owner. Never dropped; one owner per command. |
| `lifecycle` | `LifecycleEvent` | The turn spine, the session sequence, and the compaction sequence. Never dropped. |
| `narration` | `NarrationEvent` | Text for a human. Order-critical with an oldest-droppable tail. |
| `facts` | `FactRecord` | Latest-wins state snapshots, whole value per field family. |

The delivery contract of each channel (capacity, drop policy, ordering, late-subscriber rule) is `docs/bus-channels.md`. A channel is chosen by what happens when it runs ahead of its consumers.

Permission display flows through the record, not a dedicated channel:

- `InteractivePermissionResolver` mints one gate value on two concerns: `PermissionRecord::Requested` on `stream` and the same record as the `facts` snapshot. It awaits the decision on a oneshot channel and subscribes to `cancel` before it publishes.
- The card is drawn from the record: `shows_preview` says whether the call has a content slot, and `preview` carries only the content the producer alone can compute (an edit's proposed diff). A call whose content the drawer derives from its arguments — a `nu` command — carries `preview: None`, and the drawer draws the slot from the arguments. Never fabricate content in the record.
- A policy decision that opened no card rides `PermissionRecord::AutoResolved`; a denial's diff rides its `preview`.
- The viewport and sticky-control invariants in §2 still hold: the card is an inline block in the transcript, and a card never moves the sticky controls.

Do not add per-category bus channels for tool, LLM, warning, or permission events. Tool and inference records belong on `stream`; warnings belong on `narration`.
