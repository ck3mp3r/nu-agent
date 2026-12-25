//! The permission overlay: the agent and CLI rule maps layered over the config.

use std::collections::{BTreeMap, HashMap};

use super::decision::PermissionAction;
use super::support::{path_segment, value_to_action};

#[derive(Debug, Clone, Default)]
pub struct PermissionsOverlay {
    pub(super) global: Option<PermissionAction>,
    pub(super) tool_rules: BTreeMap<String, PermissionAction>,
    pub(super) nested_field_rules:
        HashMap<String, HashMap<String, Vec<(String, PermissionAction)>>>,
}

impl PermissionsOverlay {
    pub fn parse_from_cli_value(value: &serde_json::Value) -> Result<Self, String> {
        let permissions_record = value
            .as_object()
            .ok_or_else(|| "permissions must be a record/object (path: permissions)".to_string())?;

        let mut overlay = Self::default();

        for (tool_key, tool_value) in permissions_record.iter() {
            if tool_key == "*" {
                let action = value_to_action(tool_value)
                    .map_err(|msg| format!("{msg} (path: permissions.*)"))?;
                overlay.global = Some(action);
                continue;
            }

            // If value is an object, treat as nested field \u{2192} pattern \u{2192} action rules
            if let Some(field_record) = tool_value.as_object() {
                for (field_name, field_value) in field_record.iter() {
                    let Some(pattern_record) = field_value.as_object() else {
                        return Err(format!(
                            "permissions.{}.{} value must be a map of pattern -> action (path: permissions.{}.{})",
                            path_segment(tool_key),
                            field_name,
                            path_segment(tool_key),
                            field_name
                        ));
                    };
                    for (pattern, action_value) in pattern_record.iter() {
                        let action = value_to_action(action_value).map_err(|msg| {
                            format!(
                                "{msg} (path: permissions.{}.{}.{})",
                                path_segment(tool_key),
                                field_name,
                                pattern
                            )
                        })?;
                        overlay
                            .nested_field_rules
                            .entry(tool_key.to_string())
                            .or_default()
                            .entry(field_name.to_string())
                            .or_default()
                            .push((pattern.to_string(), action));
                    }
                }
                continue;
            }

            let action = value_to_action(tool_value)
                .map_err(|msg| format!("{msg} (path: permissions.{})", path_segment(tool_key)))?;
            overlay.tool_rules.insert(tool_key.to_string(), action);
        }

        Ok(overlay)
    }

    pub fn is_empty(&self) -> bool {
        self.global.is_none() && self.tool_rules.is_empty() && self.nested_field_rules.is_empty()
    }

    pub fn parse_from_yaml(mapping: &noyalib::Mapping) -> Result<Self, String> {
        let mut overlay = Self::default();

        for (yaml_key, yaml_value) in mapping.iter() {
            let key_str = yaml_key.as_str();

            if key_str == "*" {
                let action_str = yaml_value.as_str().ok_or_else(|| {
                    "permissions.* value must be a string (path: permissions.*)".to_string()
                })?;
                let action = PermissionAction::from_str(action_str).ok_or_else(|| {
                    format!(
                        "invalid permission action '{}' (path: permissions.*)",
                        action_str
                    )
                })?;
                overlay.global = Some(action);
                continue;
            }

            // If value is a mapping, treat as nested field \u{2192} pattern \u{2192} action rules
            if let Some(field_mapping) = yaml_value.as_mapping() {
                for (field_key, field_value) in field_mapping.iter() {
                    let field_name = field_key.as_str();
                    let Some(pattern_mapping) = field_value.as_mapping() else {
                        return Err(format!(
                            "permissions.{}.{} value must be a map of pattern -> action (path: permissions.{}.{})",
                            key_str, field_name, key_str, field_name
                        ));
                    };
                    for (pattern_key, action_value) in pattern_mapping.iter() {
                        let pattern = pattern_key.as_str();
                        let action_str = action_value.as_str().ok_or_else(|| {
                            format!(
                                "permissions.{}.{} value must be a string (path: permissions.{}.{}.{})",
                                key_str, field_name, key_str, field_name, pattern
                            )
                        })?;
                        let action = PermissionAction::from_str(action_str).ok_or_else(|| {
                            format!(
                                "invalid permission action '{}' (path: permissions.{}.{}.{})",
                                action_str, key_str, field_name, pattern
                            )
                        })?;
                        overlay
                            .nested_field_rules
                            .entry(key_str.to_string())
                            .or_default()
                            .entry(field_name.to_string())
                            .or_default()
                            .push((pattern.to_string(), action));
                    }
                }
                continue;
            }

            let action_str = yaml_value.as_str().ok_or_else(|| {
                format!(
                    "permissions.{} value must be a string (path: permissions.{})",
                    key_str,
                    path_segment(key_str)
                )
            })?;

            let action = PermissionAction::from_str(action_str).ok_or_else(|| {
                format!(
                    "invalid permission action '{}' (path: permissions.{})",
                    action_str,
                    path_segment(key_str)
                )
            })?;
            overlay.tool_rules.insert(key_str.to_string(), action);
        }

        Ok(overlay)
    }
}
