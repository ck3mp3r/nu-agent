//! The golden cards of the flowchart, state, container and dialect families: each
//! case the Nushell suite pins under `plugins/nu/mermaid/test/render/` is drawn by the
//! Lua twin at the same width and compared with the card the suite expects.

// region:    --- Modules

#[path = "render/support.rs"]
mod support;

#[path = "render/case_expr.rs"]
mod case_expr;

#[path = "render/pins.rs"]
mod pins;

#[path = "render/ledger.rs"]
mod ledger;

#[path = "render/flowchart.rs"]
mod flowchart;

#[path = "render/flowchart_ends.rs"]
mod flowchart_ends;

#[path = "render/flowchart_shapes.rs"]
mod flowchart_shapes;

#[path = "render/frontmatter.rs"]
mod frontmatter;

#[path = "render/contract.rs"]
mod contract;

#[path = "render/state.rs"]
mod state;

#[path = "render/swimlane.rs"]
mod swimlane;

#[path = "render/usecase.rs"]
mod usecase;

#[path = "render/architecture.rs"]
mod architecture;

#[path = "render/agentflow.rs"]
mod agentflow;

#[path = "render/block.rs"]
mod block;

#[path = "render/class.rs"]
mod class;

#[path = "render/er.rs"]
mod er;

#[path = "render/requirement.rs"]
mod requirement;

#[path = "render/c4.rs"]
mod c4;

#[path = "render/pie.rs"]
mod pie;

#[path = "render/sequence_core.rs"]
mod sequence_core;

#[path = "render/sequence_frames.rs"]
mod sequence_frames;

#[path = "render/sequence_life.rs"]
mod sequence_life;

#[path = "render/mindmap.rs"]
mod mindmap;

#[path = "render/gitgraph.rs"]
mod gitgraph;

#[path = "render/timeline.rs"]
mod timeline;

#[path = "render/treeview.rs"]
mod treeview;

#[path = "render/kanban.rs"]
mod kanban;

// endregion: --- Modules
