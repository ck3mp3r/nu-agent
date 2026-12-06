# The render core's cases: the pure renderers run here in a plain nushell, with no
# host bridge, so a change to a card's text is a failing case rather than a
# surprise at the gate. Run it from anywhere: `nu plugins/mermaid/test/render.nu`.

use std/assert

# The one bridge call the plugin makes reads the terminal width from the host. The
# stub answers it, so the suite runs in a plain nushell with no host attached.
# Sourcing, rather than importing, keeps the script's private `plugin_manifest` in
# scope beside the definitions the manifest case reads.
def agent-config [key: string] { {terminal-width: 80} }

source ../mod.nu
source render/pie.nu
source render/flowchart.nu
source render/sequence.nu
source render/state.nu
source render/subgraph.nu
source render/contract.nu
source render/flowchart-core.nu
source render/sequence-core.nu

# Every case below is listed here, so a case that stops being called is a visible
# omission rather than a silent pass.
def main [] {
    test_width_reads_the_default
    test_width_passes_through
    test_unknown_dialect_falls_back
    test_empty_content_falls_back
    test_render_mermaid_answers_the_render_record
    test_render_mermaid_preview_renders_the_fallback_card
    test_render_mermaid_rejects_an_unknown_dialect
    test_render_mermaid_rejects_an_empty_source
    test_render_mermaid_rejects_a_rejected_flowchart_line
    test_render_mermaid_rejects_a_rejected_sequence_line
    test_render_mermaid_rejects_a_rejected_pie_row
    test_manifest_declares_render_mermaid
    test_flowchart_lr_chain
    test_flowchart_tb_chain
    test_flowchart_edge_labels
    test_flowchart_node_labels
    test_flowchart_fan_out
    test_flowchart_fan_in
    test_flowchart_cycle
    test_flowchart_direction_rl
    test_flowchart_direction_bt
    test_flowchart_direction_td
    test_flowchart_grapheme_label
    test_flowchart_lr_vertical_swap
    test_flowchart_lr_label_truncation
    test_flowchart_lr_gutter_shrink
    test_flowchart_tb_rail_keeps_boxes_whole
    test_flowchart_tb_rail_reserves_its_turn_column
    test_flowchart_tb_rail_keeps_every_channel_elbow
    test_flowchart_tb_rail_meets_the_head
    test_flowchart_tb_rail_turns_outside_the_box
    test_flowchart_lr_rail_clears_the_box_below
    test_flowchart_lr_rail_chain_starts_past_the_sibling
    test_flowchart_lr_rail_keeps_every_turn_elbow
    test_flowchart_lr_rail_chain_leaves_the_head_at_the_target
    test_flowchart_tb_rail_runs_cross_merged
    test_flowchart_lr_rail_climbs_cross_merged
    test_flowchart_lr_gutter_labels_share_their_source
    test_flowchart_lr_gutter_labels_three_from_one_source
    test_flowchart_lr_gutter_labels_grow_past_the_boxes
    test_flowchart_lr_gutter_labels_keep_every_dash_run
    test_flowchart_tb_rail_head_starts_past_the_sibling
    test_flowchart_tb_rail_without_a_way_out_is_left_out
    test_flowchart_tb_fan_label_truncation
    test_flowchart_tb_fan_label_floor
    test_flowchart_lr_split_chain
    test_flowchart_comment_above_header_falls_back
    test_state_start_and_final
    test_state_connector_draws_the_chain_convention
    test_state_transition_labels
    test_state_transition_label_truncation
    test_state_transition_rail_label
    test_state_transition_turned_rail_label
    test_state_transition_self_rail_label_keeps_the_head
    test_state_transition_label_forms_stay_unsupported
    test_graph_pseudo_state_falls_back
    test_state_composite_renders
    test_state_composite_membership
    test_state_composite_nested
    test_state_composite_unsupported_falls_back
    test_flowchart_subgraph_renders
    test_flowchart_subgraph_members_tb
    test_flowchart_subgraph_id_edges_tb
    test_flowchart_subgraph_nested_tb
    test_flowchart_subgraph_direction_tb
    test_flowchart_subgraph_long_title_tb
    test_flowchart_subgraph_lr_inner_tb
    test_flowchart_subgraph_restated_edge_tb
    test_flowchart_subgraph_sibling_edge_tb
    test_flowchart_subgraph_sibling_restated_edge_tb
    test_flowchart_subgraph_descendant_restated_edge_tb
    test_flowchart_subgraph_container_id_edge_tb
    test_flowchart_subgraph_root_band_fit_tb
    test_flowchart_subgraph_members_lr
    test_flowchart_subgraph_nested_lr
    test_flowchart_subgraph_direction_lr
    test_flowchart_subgraph_turned_nesting_tb
    test_flowchart_subgraph_narrow_width_floor_tb
    test_flowchart_subgraph_unsupported_falls_back
    test_sequence_participants_and_messages
    test_sequence_dashed_reply
    test_sequence_plain_and_dashed_arrows
    test_sequence_first_message_leads
    test_sequence_self_message
    test_sequence_compact_spacing
    test_sequence_alias_truncation
    test_sequence_message_text_truncation
    test_sequence_note_falls_back
    test_sequence_alt_frame_falls_back
    test_sequence_activation_suffix_falls_back
    test_sequence_keyword_arm
    test_sequence_declarations_only
    test_sequence_four_lane_label_floor
    test_sequence_dashed_rightward
    test_pie_title_and_bars
    test_pie_bare_label
    test_pie_value_zero_track
    test_pie_percent_floors
    test_pie_negative_value_falls_back
    test_pie_unparsable_value_falls_back
    test_pie_comments_and_blanks_skipped
    test_pie_unsupported_construct_falls_back
    test_pie_label_truncation
    test_pie_value_truncation
    test_pie_title_truncation
    test_pie_decimal_values
    test_pie_comfortable_width
    test_pie_narrow_width
    test_pie_extreme_width
    test_pie_every_width_fits
    test_pie_without_rows_falls_back
    test_unlisted_header_falls_back
    print "ok: 112 cases"
}

# A card never draws past the column it is given.
def assert_card_fits [card: string, width: int] {
    for line in ($card | lines) {
        assert less or equal ($line | str length -g) $width
    }
}
