//! The session boundary's surface effects: clearing the transcript and showing
//! the startup banner.

use agnt_render::transcript::entry::STARTUP_LOGOS;

use super::AppState;

impl AppState {
    /// Show the session's opening banner: the block the pane paints above the plan
    /// from here on.
    ///
    /// The logo is the pane's boot chrome, not a row of the transcript: the plan
    /// never places it, and no pair of entries spaces it.
    pub fn show_startup_logo(&mut self) {
        use rand::RngExt;
        let idx = rand::rng().random_range(0..STARTUP_LOGOS.len());
        self.boot_chrome.show(STARTUP_LOGOS[idx]);
    }

    /// Clears the transcript (store) and resets the scroll position and token
    /// usage display. Cross-domain orchestration: transcript + scroll + status.
    ///
    /// The boot chrome belongs to the session it opened, so the clear drops it
    /// with the rows: the session that starts next shows its own.
    ///
    /// The calls the store tracked index rows this clear drops, so the tool
    /// domain drops them too. The id counter outlives the clear: a dropped id is
    /// never reused by a call the fresh session starts.
    pub fn clear_transcript(&mut self) {
        self.transcript.clear();
        self.boot_chrome.clear();
        self.record_fold.clear();
        self.tool.calls.clear();
        self.tool.active_ids_by_key.clear();
        self.scroll.scroll_offset = 0;
        self.scroll.following_tail = true;
        self.status.tokens.latest_input_tokens = None;
        self.status.tokens.latest_output_tokens = None;
        self.status.tokens.latest_total_tokens = None;
    }
}
