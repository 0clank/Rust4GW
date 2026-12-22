//! Stop and take over, pressed by the user.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Buttons for a running bot. Clones belong together: the window keeps one and the [`crate::Session`] the other.
#[derive(Clone, Debug, Default)]
pub struct Control {
    buttons: Arc<Buttons>,
}

#[derive(Debug, Default)]
struct Buttons {
    stopped: AtomicBool,
    taken_over: AtomicBool,
}

impl Control {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the run. There is no way back: a new run needs a new `Control`.
    pub fn stop(&self) {
        self.buttons.stopped.store(true, Ordering::SeqCst);
    }

    pub fn is_stopped(&self) -> bool {
        self.buttons.stopped.load(Ordering::SeqCst)
    }

    /// The user plays: the bot waits before its next command.
    pub fn take_over(&self) {
        self.buttons.taken_over.store(true, Ordering::SeqCst);
    }

    /// The bot plays again.
    pub fn release(&self) {
        self.buttons.taken_over.store(false, Ordering::SeqCst);
    }

    pub fn is_taken_over(&self) -> bool {
        self.buttons.taken_over.load(Ordering::SeqCst)
    }
}
