# The render core's cases: the pure renderers run here in a plain nushell, with no
# host bridge, so a change to a card's text is a failing case rather than a
# surprise at the gate. Run it from anywhere: `nu plugins/nu/mermaid/test/render.nu`.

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
source render/frontmatter.nu
source render/swimlanes.nu
source render/usecase.nu
source render/architecture.nu
source render/agentflow.nu
source render/block.nu
source render/rows.nu
source render/glyphs.nu
source render/class.nu
source render/er.nu
source render/ends-pairs.nu
source render/requirement.nu
source render/c4.nu
source render/mindmap.nu
source render/gitgraph.nu
source render/timeline.nu
source render/treeview.nu
source render/kanban.nu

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
    test_state_diagram_header_renders_the_v2_card
    test_render_mermaid_accepts_the_state_diagram_header
    test_state_diagram_reject_names_the_declared_family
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
    test_flowchart_dotted_headless_tb
    test_flowchart_dotted_headless_pipe_label_tb
    test_flowchart_dotted_lr
    test_flowchart_dotted_label
    test_flowchart_solid_run_outranks_dashed_stated_first
    test_flowchart_solid_run_outranks_dashed_stated_second
    test_flowchart_dotted_mix_solid
    test_flowchart_dotted_subgraph
    test_flowchart_subgraph_exit_binds_the_joint
    test_flowchart_lr_dashed_rail_binds_the_joint
    test_flowchart_ends_bidirectional_tb
    test_flowchart_ends_source_head_tb
    test_flowchart_ends_source_head_pipe_label_tb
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
    test_flowchart_thick_open_lr
    test_flowchart_thick_open_and_arrowed_in_one_block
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
    test_frontmatter_flowchart_renders
    test_frontmatter_sequence_renders
    test_frontmatter_pie_renders
    test_frontmatter_empty_block_drops
    test_frontmatter_unclosed_open_line_is_a_statement
    test_frontmatter_flowchart_line_reject_names_the_physical_line
    test_frontmatter_pie_row_reject_names_the_physical_line
    test_frontmatter_flowchart_card_matches_bare
    test_frontmatter_sequence_card_matches_bare
    test_frontmatter_pie_card_matches_bare
    test_frontmatter_unrendered_falls_back_with_source
    test_swimlane_two_lanes_matches_flowchart_card
    test_swimlane_direction_matches_flowchart_card
    test_render_mermaid_accepts_the_swimlane_header
    test_swimlane_reject_names_the_declared_family
    test_swimlane_unknown_direction_rejects
    test_usecase_actor_ellipse_rect_inside_a_boundary
    test_usecase_nested_boundaries_keep_the_walls_and_titles
    test_usecase_actor_quoted_label
    test_usecase_actor_bare_label
    test_usecase_header_direction_defaults_to_tb
    test_render_mermaid_accepts_the_usecase_header
    test_usecase_unclosed_system_boundary_rejects
    test_usecase_actor_empty_text_rejects
    test_usecase_reject_names_the_declared_family
    test_architecture_group_and_services
    test_architecture_junction_draws_its_box
    test_architecture_nested_groups_keep_their_titles
    test_architecture_labelled_edge_carries_its_text
    test_architecture_reversed_head_edge_draws_the_flowchart_card
    test_render_mermaid_accepts_the_architecture_header
    test_architecture_missing_group_rejects
    test_architecture_group_declared_twice_rejects
    test_architecture_group_cycle_rejects
    test_architecture_missing_side_rejects
    test_architecture_unclosed_declaration_rejects
    test_agentflow_basic_aliases_tb
    test_agentflow_nested_flows_keep_the_walls_and_titles
    test_agentflow_every_alias_shape
    test_agentflow_headless_dotted_edge
    test_agentflow_failure_edge_cross_end
    test_agentflow_labelled_edge_and_chain
    test_agentflow_header_directions_and_default
    test_render_mermaid_accepts_the_agentflow_header
    test_agentflow_unknown_alias_rejects
    test_agentflow_malformed_tail_rejects
    test_agentflow_unclosed_flow_rejects
    test_block_columns_three_with_spans
    test_block_nested_composite_keeps_its_walls
    test_block_space_cell_draws_nothing
    test_block_aligned_connectors
    test_block_diagonal_connector_draws_elbow
    test_block_diagonal_connector_reads_upward
    test_block_diagonal_connector_across_a_spanned_box
    test_block_missing_columns_rejects
    test_block_columns_auto_rejects
    test_block_self_edge_rejects
    test_block_columns_too_large_rejects
    test_block_arrow_rejects
    test_render_mermaid_accepts_the_block_header
    test_rows_box_paints_title_rule_and_members
    test_rows_box_rule_row_carries_its_text
    test_rows_box_mixed_layer_aligns_the_walls
    test_rows_box_edge_anchors_at_its_walls
    test_rows_box_member_row_cuts_to_its_span
    test_glyph_chain_arrow_and_diamond
    test_glyph_triangle_open_end
    test_glyph_diamond_open_ends
    test_glyph_bar_ends
    test_glyph_foot_mirrors_by_direction
    test_glyph_dashed_edge_keeps_its_diamond
    test_class_box_rows_and_stereotype
    test_class_label_and_member_lines
    test_class_relation_separators
    test_class_cardinalities_fold_into_the_label
    test_class_notes_attach_and_float
    test_class_v2_header_and_direction_ignored
    test_class_unclosed_body_rejects
    test_class_member_line_outside_a_class_rejects
    test_class_unknown_separator_rejects
    test_render_mermaid_accepts_the_class_header
    test_class_namespace_walls_hold_classes_and_relation
    test_class_nested_namespace_walls
    test_class_generic_title_and_member_rows
    test_class_namespace_rejects
    test_class_namespace_note_draws_inside_the_walls
    test_er_entity_attribute_rows
    test_er_bare_mentions_and_bar_circle_ends
    test_er_crow_foot_ends_both_directions
    test_er_both_ends_in_one_card_tb_and_lr
    test_er_dotted_relation_with_label
    test_er_relation_without_label
    test_er_three_entity_chain
    test_er_unmatched_brace_rejects
    test_er_unknown_end_token_rejects
    test_er_attribute_with_one_token_rejects
    test_render_mermaid_accepts_the_er_header
    test_ends_pair_bar_bar
    test_ends_pair_bar_circle
    test_ends_pair_foot_circle
    test_ends_pair_foot_bar
    test_ends_pair_both_ends_at_depth_four
    test_ends_pair_mirrors_bt_and_rl
    test_ends_pair_default_channel_keeps_one_cell_cards
    test_ends_pair_in_er_relations
    test_requirement_box_field_rows
    test_requirement_element_box_and_satisfies_relation
    test_requirement_two_relation_chain
    test_requirement_unknown_kind_rejects
    test_requirement_unknown_relation_verb_rejects
    test_requirement_unpaired_brace_rejects
    test_requirement_undeclared_id_rejects
    test_requirement_self_relation_rejects
    test_render_mermaid_accepts_the_requirement_header
    test_c4_context_person_system_ext_and_rel
    test_c4_nested_system_boundary
    test_c4_container_tech_row_and_five_arg_rel
    test_c4_missing_arg_and_title_line
    test_render_mermaid_accepts_the_c4_headers
    test_c4_enterprise_boundary_nests_system_boundary
    test_c4_container_boundary_walls
    test_c4_birel_arrows_both_ends
    test_c4_directed_relations_carry_their_side
    test_c4_unbalanced_brace_rejects
    test_c4_undeclared_id_rejects
    test_mindmap_root_children_alternate_sides
    test_mindmap_three_levels_stack_under_their_parent
    test_mindmap_node_forms_and_icon_suffix
    test_mindmap_single_child_on_the_left
    test_mindmap_frontmatter_keeps_physical_lines
    test_mindmap_indent_jump_rejects
    test_mindmap_unknown_shape_rejects
    test_mindmap_empty_body_rejects
    test_render_mermaid_accepts_the_mindmap_header
    test_gitgraph_commits_on_main
    test_gitgraph_branch_opens_an_elbow
    test_gitgraph_checkout_and_merge
    test_gitgraph_merged_rail_ends_at_the_merge
    test_gitgraph_tag_draws_below_the_dot
    test_gitgraph_type_and_order_attributes_ignored
    test_render_mermaid_accepts_the_gitgraph_headers
    test_gitgraph_cherry_pick_rejects
    test_gitgraph_unknown_statement_rejects
    test_gitgraph_merge_rejects_a_commit_only_attribute
    test_gitgraph_merge_of_undeclared_branch_rejects
    test_timeline_two_periods_columns
    test_timeline_period_with_two_events
    test_timeline_period_only_line
    test_timeline_three_columns_keep_declaration_order
    test_timeline_long_event_cut_at_width
    test_timeline_title_and_section_draw_nothing
    test_render_mermaid_accepts_the_timeline_header
    test_timeline_colour_statement_rejects
    test_timeline_event_line_starting_with_colon_rejects
    test_timeline_empty_body_rejects
    test_treeview_indented_rows_and_ancestor_rails
    test_treeview_three_levels_keep_the_ancestor_rail
    test_treeview_box_drawing_input_reads_depth_from_the_column
    test_treeview_box_drawing_depth_reads_space_prefixed_columns
    test_treeview_heavy_box_drawing_input_and_indented_block
    test_treeview_directory_slash_and_quoted_label
    test_treeview_description_draws_on_its_own_row
    test_treeview_class_and_icon_suffixes_draw_nothing
    test_treeview_root_with_one_child
    test_treeview_long_label_cut_at_width
    test_render_mermaid_accepts_the_treeview_headers
    test_treeview_indent_jump_rejects
    test_treeview_foreign_shape_rejects
    test_treeview_empty_body_rejects
    test_kanban_three_columns_carry_their_cards
    test_kanban_quoted_and_labelled_cards
    test_kanban_metadata_suffix_draws_nothing
    test_kanban_empty_column
    test_kanban_long_card_cut_at_width
    test_render_mermaid_accepts_the_kanban_header
    test_kanban_indent_jump_rejects
    test_kanban_unknown_shape_rejects
    test_kanban_empty_body_rejects
    test_flowchart_self_edge_rejects
    test_flowchart_self_edge_in_a_chain_rejects
    test_class_self_relation_rejects
    test_er_self_relation_rejects
    print "ok: 466 cases"
}

# A card never draws past the column it is given.
def assert_card_fits [card: string, width: int] {
    for line in ($card | lines) {
        assert less or equal ($line | str length -g) $width
    }
}
