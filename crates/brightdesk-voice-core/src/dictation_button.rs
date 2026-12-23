//! State model for the single, manually clicked dictation toggle.
//!
//! The product renders one Dictation button. Activating that same button while
//! Off requests start; activating it while Listening requests stop. Mouse
//! click is the primary interaction, and the native button's standard keyboard
//! and assistive-technology activation must invoke the identical action.
//! Starting/stopping activations are ignored so a second action cannot race an
//! unfinished transition. This type models state only; the product UI owns the
//! accessible control and visual state.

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
    /// Products must bind this action to the one accessible Dictation button.
    /// Mouse click is the primary interaction; the native button's standard
    /// keyboard and assistive-technology activation must call this same method.
    /// Do not expose separate Start and Stop buttons or a global hotkey that
    /// starts listening without deliberate activation of this control.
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
