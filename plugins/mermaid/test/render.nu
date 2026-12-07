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
source render/labels.nu
source render/flowchart-core.nu
source render/flowchart-dashed.nu
source render/flowchart-ends.nu
source render/flowchart-lists.nu
source render/flowchart-thick.nu
source render/flowchart-shapes-round.nu
source render/flowchart-shapes-pointed.nu
source render/sequence-core.nu
source render/sequence-life.nu
source render/sequence-frames.nu

# Every case below is listed here, so a case that stops being called is a visible
# omission rather than a silent pass.
def main [] {
    test_width_reads_the_default
    test_width_passes_through
    test_render_zero_width_draws_the_default_card
    test_render_negative_width_draws_the_default_card
    test_label_cut_budget_one_cuts_to_ellipsis
    test_label_cut_budget_two_unchanged
    test_label_cut_budget_three_unchanged
    test_label_cut_budget_one_short_label
    test_unknown_dialect_falls_back
    test_empty_content_falls_back
    test_render_mermaid_answers_the_render_record
    test_render_mermaid_preview_renders_the_fallback_card
    test_render_mermaid_rejects_an_unknown_dialect
    test_render_mermaid_reports_the_shifted_header_line
    test_render_mermaid_reports_the_shifted_state_header_line
    test_render_mermaid_rejects_an_empty_source
    test_render_mermaid_rejects_a_rejected_flowchart_line
    test_render_mermaid_names_the_declared_family
    test_render_mermaid_reports_the_physical_line
    test_flowchart_subgraph_never_closed_names_its_opener
    test_state_composite_never_closed_names_its_opener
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
    test_fan_narrow_three_leaves_fits
    test_fan_narrow_clips
    test_fan_degrade_rungs_order
    test_fan_floor_boundary
    test_flowchart_lr_split_chain
    test_flowchart_dotted_tb
    test_flowchart_dotted_lr
    test_flowchart_dotted_label
    test_flowchart_solid_run_outranks_dashed_stated_first
    test_flowchart_solid_run_outranks_dashed_stated_second
    test_flowchart_dotted_mix_solid
    test_flowchart_dotted_subgraph
    test_flowchart_subgraph_exit_binds_the_joint
    test_flowchart_lr_dashed_rail_binds_the_joint
    test_flowchart_ends_bidirectional_tb
    test_flowchart_ends_circles_tb
    test_flowchart_ends_crosses_tb
    test_flowchart_ends_target_circle_tb
    test_flowchart_ends_target_cross_tb
    test_flowchart_ends_arrow_through_circle_tb
    test_flowchart_ends_arrow_through_cross_tb
    test_flowchart_ends_arrow_through_mixed_tb
    test_flowchart_ends_dotted_pipe_label_tb
    test_flowchart_ends_bidirectional_lr
    test_flowchart_ends_bidirectional_rail_tb
    test_flowchart_ends_bidirectional_rail_lr
    test_flowchart_ends_mix_solid_tb
    test_flowchart_ends_pipe_bidirectional_tb
    test_flowchart_ends_pipe_circle_tb
    test_flowchart_ends_pipe_glyph_forms_tb
    test_flowchart_ends_dotted_bidirectional_tb
    test_flowchart_ends_dotted_glyphs_tb
    test_flowchart_ends_dotted_pipe_tb
    test_flowchart_ends_dotted_rail_lr
    test_flowchart_ends_pipe_mix_tb
    test_flowchart_ends_state_stays_rejected
    test_flowchart_ends_long_arrow_rejects
    test_flowchart_ends_long_circle_rejects
    test_flowchart_ends_long_cross_rejects
    test_flowchart_ends_long_cross_end_rejects
    test_flowchart_ends_long_arrow_through_glyph_rejects
    test_flowchart_ends_glyph_kept_rejected
    test_flowchart_ends_dotted_run_rejects
    test_flowchart_ends_state_dotted_stays_rejected
    test_flowchart_lists_source_two_targets
    test_flowchart_lists_cross_product_four
    test_flowchart_lists_bare_declaration
    test_flowchart_lists_in_a_subgraph
    test_flowchart_lists_subgraph_namesake_stays_rejected
    test_flowchart_lists_label_on_every_pair
    test_flowchart_lists_dotted_source_list
    test_flowchart_lists_label_amp_stays_text
    test_flowchart_lists_state_stays_rejected
    test_flowchart_lists_chain_with_list_stays_rejected
    test_flowchart_lists_hyphenated_container_rejects
    test_flowchart_lists_hyphenated_label_rejects
    test_flowchart_lists_amp_list_hyphen_rejects
    test_flowchart_thick_tb
    test_flowchart_thick_lr
    test_flowchart_thick_open_tb
    test_flowchart_thick_label_tb
    test_flowchart_thick_pipe_lr
    test_flowchart_thick_shares_the_cell
    test_flowchart_thick_run_outranks_solid_stated_first
    test_flowchart_thick_run_outranks_solid_stated_second
    test_flowchart_thick_run_outranks_dashed_stated_first
    test_flowchart_thick_run_outranks_dashed_stated_second
    test_flowchart_thick_rail_tb
    test_flowchart_thick_state_stays_rejected
    test_flowchart_shapes_round_stadium_tb
    test_flowchart_shapes_round_cylinder_tb
    test_flowchart_shapes_round_cylinder_bt
    test_flowchart_shapes_round_subroutine_tb
    test_flowchart_shapes_round_subroutine_lr
    test_flowchart_shapes_round_ends_tb
    test_flowchart_shapes_round_mix_lr
    test_flowchart_shapes_round_mix_rl
    test_flowchart_shapes_round_chain_bt
    test_flowchart_shapes_pointed_hexagon_tb
    test_flowchart_shapes_pointed_parallelogram_tb
    test_flowchart_shapes_pointed_parallelogram_back_tb
    test_flowchart_shapes_pointed_trapezoid_tb
    test_flowchart_shapes_pointed_trapezoid_back_tb
    test_flowchart_shapes_pointed_asym_tb
    test_flowchart_shapes_pointed_hexagon_lr
    test_flowchart_shapes_pointed_mix_lr
    test_flowchart_shapes_pointed_asym_rl
    test_flowchart_shapes_pointed_parallelogram_bt
    test_bare_dash_node_declares
    test_state_dotted_stays_rejected
    test_flowchart_comment_above_header_renders
    test_flowchart_comment_interior_renders
    test_flowchart_label_comment_text_stays_literal
    test_state_start_and_final
    test_state_connector_draws_the_chain_convention
    test_state_transition_labels
    test_state_transition_label_truncation
    test_state_transition_rail_label
    test_state_transition_turned_rail_label
    test_state_transition_self_rail_label_keeps_the_head
    test_state_transition_label_forms_stay_unsupported
    test_state_alias_labels_the_node
    test_state_quoted_first_alias_renders
    test_state_quoted_first_multiword_renders
    test_state_quoted_empty_alias_rejects
    test_state_fork_bar_renders
    test_state_join_bar_renders
    test_state_bar_mix_with_plain_states
    test_state_bar_source_keeps_the_head_over_each_target
    test_state_description_labels_the_node
    test_state_bare_note_line_describes_a_node
    test_state_description_mix_with_transitions
    test_state_description_truncation
    test_graph_pseudo_state_falls_back
    test_state_composite_renders
    test_state_composite_membership
    test_state_composite_nested
    test_state_composite_unsupported_falls_back
    test_state_composite_hyphenated_namesake_rejects
    test_state_alias_namesake_rejects
    test_state_alias_namesake_hyphenated_rejects
    test_state_note_rides_its_state_band
    test_state_note_cut_to_the_card_width
    test_state_note_in_a_shared_band
    test_state_note_text_rides_the_ladder_budget
    test_state_note_for_an_undeclared_id_draws_below_the_band
    test_state_note_on_a_fork_bar_stays_under_it
    test_state_note_and_a_turned_rail_keep_their_cells
    test_state_note_keeps_its_row_under_a_connector
    test_flowchart_subgraph_renders
    test_flowchart_subgraph_members_tb
    test_flowchart_subgraph_id_edges_tb
    test_flowchart_subgraph_exit_solid_binds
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
    test_sequence_comment_renders
    test_sequence_dashed_reply
    test_sequence_plain_and_dashed_arrows
    test_sequence_first_message_leads
    test_sequence_self_message
    test_sequence_compact_spacing
    test_sequence_alias_truncation
    test_sequence_message_text_truncation
    test_sequence_note_renders
    test_sequence_note_left_right
    test_sequence_actor_prefix
    test_sequence_autonumber_prefixes
    test_sequence_note_forms_unsupported_fall_back
    test_sequence_alt_else_frame
    test_sequence_opt_frame
    test_sequence_loop_frame_nests_rect
    test_sequence_par_and_frame
    test_sequence_break_frame
    test_sequence_frame_nesting_depth
    test_sequence_frame_narrow_width
    test_sequence_rect_label_frame
    test_sequence_frame_clears_its_members
    test_sequence_nested_frame_clears_a_right_note
    test_sequence_nested_frame_clears_a_left_note
    test_sequence_frame_keeps_a_left_note_inside
    test_sequence_malformed_frames_fall_back
    test_sequence_activation_bar_renders
    test_sequence_activation_one_row_span
    test_sequence_activation_one_row_close_lands_clean
    test_sequence_activation_inside_a_frame
    test_sequence_destroy_stops_lifeline
    test_sequence_create_box_at_row
    test_sequence_create_alone_renders
    test_sequence_create_lane_stands_beside_messages
    test_sequence_create_participant_keyword
    test_sequence_create_keyword_actor
    test_sequence_destroy_keyword
    test_sequence_create_self_message_keeps_the_box
    test_sequence_activation_unpaired_rejects
    test_sequence_standalone_activate_deactivate
    test_sequence_standalone_activate_inside_a_frame
    test_sequence_standalone_activate_nounpair_rejects
    test_sequence_standalone_double_activate_rejects
    test_sequence_keyword_arm
    test_sequence_declarations_only
    test_sequence_four_lane_tight_rung_fits
    test_sequence_two_lane_narrow_fits
    test_sequence_bare_floor_boundary
    test_sequence_three_lane_clips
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
    print "ok: 275 cases"
}

# A card never draws past the column it is given.
def assert_card_fits [card: string, width: int] {
    for line in ($card | lines) {
        assert less or equal ($line | str length -g) $width
    }
}
