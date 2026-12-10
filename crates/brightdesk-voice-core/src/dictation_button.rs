//! State model for the single, manually clicked dictation toggle.
//!
//! The product renders one Dictation button. A mouse click while Off requests
//! start; a click while Listening requests stop. Starting/stopping clicks are
//! ignored so a second click cannot race an unfinished transition. This type
//! models the state only; the product UI is responsible for accepting mouse
//! clicks and rendering the corresponding accessible visual state.

/// User-visible lifecycle state for the single Dictation button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DictationButtonState {
    /// Dictation is inactive; the next click requests start.
    #[default]
    Off,
    /// Start has been requested; wait for the host's started/failed event.
    Starting,
    /// Microphone capture and dictation are active; the next click requests stop.
    Listening,
    /// Stop has been requested; wait for the host's stopped/failed event.
    Stopping,
}

/// Action requested by clicking the single Dictation button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictationButtonAction {
    Start,
    Stop,
    /// Ignore clicks during an in-flight transition.
    NoOp,
}

impl DictationButtonState {
    /// Handles one click on the single Dictation button.
    ///
    /// Products must bind this click handler to the mouse button and must not
    /// expose separate Start and Stop buttons. Keyboard or voice activation is
    /// outside this specific mouse-only control requirement.
    pub fn click(&mut self) -> DictationButtonAction {
        match self {
            Self::Off => {
                *self = Self::Starting;
                DictationButtonAction::Start
            }
            Self::Listening => {
                *self = Self::Stopping;
                DictationButtonAction::Stop
            }
            Self::Starting | Self::Stopping => DictationButtonAction::NoOp,
        }
    }

    /// Confirms that microphone capture and dictation have actually started.
    pub fn on_started(&mut self) -> bool {
        if *self != Self::Starting {
            return false;
        }
        *self = Self::Listening;
        true
    }

    /// Confirms normal completion after the user clicked the button to stop.
    pub fn on_stopped(&mut self) -> bool {
        if *self != Self::Stopping {
            return false;
        }
        *self = Self::Off;
        true
    }

    /// Returns to Off after start failure, cancellation, capture failure,
    /// target loss, or application shutdown.
    pub fn on_terminal(&mut self) {
        *self = Self::Off;
    }

    /// Returns whether the microphone/dictation session is confirmed active.
    pub fn is_listening(&self) -> bool {
        *self == Self::Listening
    }
}
