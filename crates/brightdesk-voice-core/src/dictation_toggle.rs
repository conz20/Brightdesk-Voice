//! Shared state for the single Dictation on/off button.
//!
//! Every Brightdesk product uses one Dictation control. The first activation
//! requests microphone/session start; the next activation requests stop.
//! There is no separate Start button, Stop button, or Voice Commands switch.
//!
//! This module does not open a microphone or execute commands. The product
//! host performs the returned action. It must call `stop` if starting fails
//! and whenever the session ends because of cancellation, failure, target
//! loss, or application shutdown.

/// Action the product host must perform after the Dictation button is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictationToggleAction {
    /// Start a user-initiated dictation session and microphone capture.
    StartDictation,
    /// Stop microphone capture and finalize the active dictation session.
    StopDictation,
}

/// Shared on/off state for the single Dictation button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DictationToggleState {
    active: bool,
}

impl DictationToggleState {
    /// Applies one press of the single Dictation button.
    ///
    /// Pressing while inactive turns dictation on and returns
    /// [`StartDictation`](DictationToggleAction::StartDictation). Pressing
    /// while active turns dictation off and returns
    /// [`StopDictation`](DictationToggleAction::StopDictation).
    pub fn toggle(&mut self) -> DictationToggleAction {
        if self.active {
            self.active = false;
            DictationToggleAction::StopDictation
        } else {
            self.active = true;
            DictationToggleAction::StartDictation
        }
    }

    /// Resets the control to off after startup failure or any terminal path.
    ///
    /// This method is safe to call repeatedly.
    pub fn stop(&mut self) {
        self.active = false;
    }

    /// Returns whether dictation is currently represented as active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns whether a future local command matcher may inspect transcript
    /// text for an allowlisted dictation command.
    ///
    /// This is not a second mode or a second button. Command matching is only
    /// possible within the active user-started dictation session. The matcher
    /// must use a reviewed locale grammar and return ambiguous phrases as
    /// literal text; this gate never executes a product action.
    pub fn may_interpret_as_command(&self) -> bool {
        self.active
    }
}
