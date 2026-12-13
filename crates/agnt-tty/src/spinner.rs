//! The spinner lifecycle: whether the live line is the spinner's to paint.
//!
//! The glyph is not here. The running frames belong to the shared projection
//! (`agnt_render`'s `ItemStatus`), which cycles them off the clock, so no locale
//! or charset choice is made on this surface. This type owns one fact: an enabled
//! spinner that has started holds the line, and a stopped one gives it up.

#[derive(Debug, Clone)]
pub struct SpinnerState {
    enabled: bool,
    active: bool,
}

impl SpinnerState {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            active: false,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn start(&mut self) {
        if self.enabled {
            self.active = true;
        }
    }

    pub fn stop(&mut self) {
        self.active = false;
    }
}
