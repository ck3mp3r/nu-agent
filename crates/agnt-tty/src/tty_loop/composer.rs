//! The prompt line's model: the draft, the cursor, the history, and the queue.
//!
//! The state is the whole of what the composer is: every key the loop folds
//! lands here as a delta, and the view derives the line from this state alone.
//! Nothing here reads or writes a terminal — a draft is text and a cursor is an
//! index into it.

use std::collections::VecDeque;

use agnt_kernel::PromptStamps;

// region:    --- Types

/// The prompt line, as the loop folds it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ComposerModel {
    draft: String,
    /// The cursor, as a character index into `draft`.
    cursor: usize,
    /// Every submitted prompt, oldest first.
    history: Vec<String>,
    /// Where a history walk currently points, when one is open.
    history_index: Option<usize>,
    /// Prompts typed while a turn ran, each with the footer facts its accept knew.
    queue: VecDeque<QueuedPrompt>,
    /// Whether a turn is running: the editing keys are dropped, Enter queues.
    locked: bool,
}

/// One prompt waiting behind the running turn: the text the user typed, and the
/// identity pair the session ran as when the line accepted it.
///
/// The facts are the accept's, not the dispatch's: the pair can move while the
/// prompt waits, and the block a user reads names the session that took the
/// submission rather than the one that later runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct QueuedPrompt {
    text: String,
    stamps: PromptStamps,
}

// endregion: --- Types

// region:    --- Methods

impl ComposerModel {
    /// Insert one character at the cursor.
    pub(crate) fn insert_char(&mut self, ch: char) {
        let at = self.byte_index(self.cursor);
        self.draft.insert(at, ch);
        self.cursor += 1;
        self.history_index = None;
    }

    /// Insert text at the cursor, one character at a time so the cursor stays a
    /// character index past a multi-byte paste.
    pub(crate) fn insert_text(&mut self, text: &str) {
        for ch in text.chars() {
            self.insert_char(ch);
        }
    }

    /// Delete the character before the cursor.
    pub(crate) fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let from = self.byte_index(self.cursor - 1);
        let to = self.byte_index(self.cursor);
        self.cursor -= 1;
        self.draft.replace_range(from..to, "");
        self.history_index = None;
        true
    }

    /// Delete the character under the cursor.
    pub(crate) fn delete_forward(&mut self) -> bool {
        if self.cursor >= self.char_len() {
            return false;
        }
        let from = self.byte_index(self.cursor);
        let to = self.byte_index(self.cursor + 1);
        self.draft.replace_range(from..to, "");
        self.history_index = None;
        true
    }

    /// Move the cursor one character left.
    pub(crate) fn move_left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    /// Move the cursor one character right.
    pub(crate) fn move_right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.char_len());
    }

    /// Move the cursor to the draft's start.
    pub(crate) fn move_home(&mut self) {
        self.cursor = 0;
    }

    /// Move the cursor past the draft's last character.
    pub(crate) fn move_end(&mut self) {
        self.cursor = self.char_len();
    }

    /// Drop everything from the cursor back to the line's start.
    pub(crate) fn kill_to_start(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let to = self.byte_index(self.cursor);
        self.draft.replace_range(0..to, "");
        self.cursor = 0;
        self.history_index = None;
        true
    }

    /// Drop everything from the cursor to the line's end.
    pub(crate) fn kill_to_end(&mut self) -> bool {
        if self.cursor >= self.char_len() {
            return false;
        }
        let from = self.byte_index(self.cursor);
        self.draft.truncate(from);
        self.history_index = None;
        true
    }

    /// Replace the draft with the previous history entry.
    pub(crate) fn history_up(&mut self) -> bool {
        if self.history.is_empty() {
            return false;
        }
        let index = match self.history_index {
            Some(index) => index.saturating_sub(1),
            None => self.history.len() - 1,
        };
        self.history_index = Some(index);
        self.draft = self.history[index].clone();
        self.move_end();
        true
    }

    /// Walk the history forward, ending on the empty draft past the newest entry.
    pub(crate) fn history_down(&mut self) -> bool {
        let Some(index) = self.history_index else {
            return false;
        };
        if index + 1 >= self.history.len() {
            self.history_index = None;
            self.draft.clear();
            self.cursor = 0;
            return true;
        }
        self.history_index = Some(index + 1);
        self.draft = self.history[index + 1].clone();
        self.move_end();
        true
    }

    /// Take the draft as a submitted prompt, leaving the line empty.
    ///
    /// The submitted text joins the history, so a later walk can reach it.
    pub(crate) fn submit(&mut self) -> Option<String> {
        let draft = self.take_draft();
        if draft.trim().is_empty() {
            return None;
        }
        self.history.push(draft.clone());
        self.history_index = None;
        Some(draft)
    }

    /// Take the draft as a queued prompt, leaving the line empty.
    ///
    /// A prompt typed while a turn runs is queued, not dropped: the settle arm
    /// drains the queue into the next turn. The facts are the ones its accept
    /// knew, held with the text so a later dispatch cannot restate them.
    pub(crate) fn queue_draft(&mut self, stamps: PromptStamps) -> bool {
        let draft = self.take_draft();
        if draft.trim().is_empty() {
            return false;
        }
        self.queue.push_back(QueuedPrompt {
            text: draft,
            stamps,
        });
        true
    }

    /// Take the queued prompts as one submission, leaving the queue empty.
    ///
    /// A prompt typed while a turn runs is queued, not dropped: the settle arm
    /// drains the whole stack into the next turn as one prompt. The prompts keep
    /// their own line, so the submitted block reads with the same one-row-per-prompt
    /// rhythm the waiting stack draws with.
    ///
    /// The stack is one submission, so it answers one pair of facts: the one the
    /// prompt that opened it was accepted with.
    pub(crate) fn take_queue(&mut self) -> Option<(String, PromptStamps)> {
        let queue = std::mem::take(&mut self.queue);
        let stamps = queue.front()?.stamps.clone();
        let stack: Vec<String> = queue.into_iter().map(|prompt| prompt.text).collect();
        Some((stack.join("\n"), stamps))
    }

    /// Take the draft as it stands, leaving the line empty.
    pub(crate) fn take_draft(&mut self) -> String {
        self.cursor = 0;
        std::mem::take(&mut self.draft)
    }

    /// Drop the draft without submitting it.
    pub(crate) fn clear(&mut self) {
        self.draft.clear();
        self.cursor = 0;
        self.history_index = None;
    }

    /// Set whether a turn is running.
    pub(crate) fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }
}

// endregion: --- Methods

// region:    --- Accessors

impl ComposerModel {
    pub(crate) fn draft(&self) -> &str {
        &self.draft
    }

    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    pub(crate) fn locked(&self) -> bool {
        self.locked
    }

    /// The prompts waiting behind the running turn, oldest first, each with the
    /// facts its accept knew.
    pub(crate) fn queue(&self) -> impl Iterator<Item = (&str, &PromptStamps)> {
        self.queue
            .iter()
            .map(|prompt| (prompt.text.as_str(), &prompt.stamps))
    }
}

// endregion: --- Accessors

// region:    --- Support

impl ComposerModel {
    /// The character count of the draft.
    fn char_len(&self) -> usize {
        self.draft.chars().count()
    }

    /// The byte offset of `index` characters into the draft.
    fn byte_index(&self, index: usize) -> usize {
        self.draft
            .char_indices()
            .nth(index)
            .map_or(self.draft.len(), |(offset, _)| offset)
    }
}

// endregion: --- Support
