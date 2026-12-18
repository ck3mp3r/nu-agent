use super::{ToolCallLine, ToolCallStatus};
use agnt_runtime::protocol::events::ToolCallId;
use std::collections::{HashMap, VecDeque};

pub(super) struct ToolCallBookkeeping<'a> {
    calls: &'a mut Vec<ToolCallLine>,
    active_ids_by_key: &'a mut HashMap<String, VecDeque<u64>>,
    next_tool_call_id: &'a mut u64,
}

impl<'a> ToolCallBookkeeping<'a> {
    pub(super) fn new(
        calls: &'a mut Vec<ToolCallLine>,
        active_ids_by_key: &'a mut HashMap<String, VecDeque<u64>>,
        next_tool_call_id: &'a mut u64,
    ) -> Self {
        Self {
            calls,
            active_ids_by_key,
            next_tool_call_id,
        }
    }

    pub(super) fn start_tool_call(&mut self, key: &ToolCallId, block_index: usize) {
        let id = self.next_id();

        self.calls.push(ToolCallLine::new(
            id,
            ToolCallStatus::InProgress,
            key.clone(),
            Some(block_index),
        ));
        self.active_ids_by_key
            .entry(key.as_str().to_string())
            .or_default()
            .push_back(id);
    }

    fn next_id(&mut self) -> u64 {
        let id = *self.next_tool_call_id;
        *self.next_tool_call_id = self.next_tool_call_id.saturating_add(1);
        id
    }

    /// Pop the active call for `key` and stamp its terminal status. Returns the
    /// entry index when the call was tracked.
    pub(super) fn finish_tool_call(&mut self, key: &ToolCallId, success: bool) -> Option<usize> {
        let key = key.as_str().to_string();
        let maybe_id = self
            .active_ids_by_key
            .get_mut(&key)
            .and_then(|ids| ids.pop_front());
        if self
            .active_ids_by_key
            .get(&key)
            .is_some_and(|ids| ids.is_empty())
        {
            self.active_ids_by_key.remove(&key);
        }

        let id = maybe_id?;
        let tool = self.calls.iter_mut().find(|tool| tool.id == id)?;
        tool.status = match success {
            true => ToolCallStatus::Done,
            false => ToolCallStatus::Failed,
        };
        tool.block_index
    }
}
