//! Explicit, session-scoped opt-in state for spoken-command interpretation.
//!
//! This module does not parse phrases or execute commands. It provides the
//! small state gate that a future command parser must check before it may
//! interpret transcript text as a command. Products must enable the mode only
//! in response to an explicit, accessible user action.

/// Errors returned when changing the mode outside a valid dictation session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictationModeError {
    /// A session is already active; it cannot be silently replaced.
    SessionAlreadyActive,
    /// Voice-command mode can only be changed during an active session.
    NoActiveSession,
}

/// Session-scoped gate for literal dictation and optional voice commands.
///
/// The default is inactive with voice commands disabled. Starting a session
/// always begins in literal-dictation mode. Products may enable command mode
/// only after the user explicitly turns it on. Every terminal session path
/// (stop, cancel, failure, target loss, or application shutdown) must call
/// [`end_session`](Self::end_session), which restores the safe default.
///
/// This type does not itself identify user gestures; that responsibility
/// belongs to the product-owned accessible control and trusted host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DictationModeState {
    session_active: bool,
    voice_commands_enabled: bool,
}

impl DictationModeState {
    /// Begins a dictation session in literal mode.
    ///
    /// An existing session is never replaced by a second start request.
    pub fn begin_session(&mut self) -> Result<(), DictationModeError> {
        if self.session_active {
            return Err(DictationModeError::SessionAlreadyActive);
        }

        self.session_active = true;
        self.voice_commands_enabled = false;
        Ok(())
    }

    /// Enables or disables command interpretation for the active session.
    ///
    /// A product should call this only after an explicit user action on its
    /// own Voice Commands control. Passing `false` immediately restores
    /// literal dictation. The state cannot be changed when no session is active.
    pub fn set_voice_commands_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<(), DictationModeError> {
        if !self.session_active {
            return Err(DictationModeError::NoActiveSession);
        }

        self.voice_commands_enabled = enabled;
        Ok(())
    }

    /// Returns whether a dictation session is active.
    pub fn session_active(&self) -> bool {
        self.session_active
    }

    /// Returns whether the user-enabled voice-command mode is active.
    pub fn voice_commands_enabled(&self) -> bool {
        self.session_active && self.voice_commands_enabled
    }

    /// Returns whether transcript text may be considered for command matching.
    ///
    /// A future parser must check this gate before attempting command
    /// interpretation. A false result means transcript text remains literal.
    pub fn may_interpret_as_command(&self) -> bool {
        self.session_active && self.voice_commands_enabled
    }

    /// Ends the session and resets to literal dictation/off.
    ///
    /// Call this for every terminal path, including stop, cancel, failure,
    /// target loss, and application shutdown. It is safe to call repeatedly.
    pub fn end_session(&mut self) {
        self.session_active = false;
        self.voice_commands_enabled = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{DictationModeError, DictationModeState};

    #[test]
    fn default_state_is_inactive_and_literal() {
        let state = DictationModeState::default();

        assert!(!state.session_active());
        assert!(!state.voice_commands_enabled());
        assert!(!state.may_interpret_as_command());
    }

    #[test]
    fn command_mode_requires_an_active_session() {
        let mut state = DictationModeState::default();

        assert_eq!(
            state.set_voice_commands_enabled(true),
            Err(DictationModeError::NoActiveSession)
        );
        assert!(!state.may_interpret_as_command());
    }

    #[test]
    fn begin_session_resets_command_mode_to_off() {
        let mut state = DictationModeState::default();

        state.begin_session().unwrap();

        assert!(state.session_active());
        assert!(!state.voice_commands_enabled());
        assert!(!state.may_interpret_as_command());
    }

    #[test]
    fn explicit_enable_opens_the_command_interpretation_gate() {
        let mut state = DictationModeState::default();
        state.begin_session().unwrap();

        state.set_voice_commands_enabled(true).unwrap();

        assert!(state.may_interpret_as_command());
    }

    #[test]
    fn disabling_command_mode_returns_to_literal_dictation() {
        let mut state = DictationModeState::default();
        state.begin_session().unwrap();
        state.set_voice_commands_enabled(true).unwrap();

        state.set_voice_commands_enabled(false).unwrap();

        assert!(!state.voice_commands_enabled());
        assert!(!state.may_interpret_as_command());
        assert!(state.session_active());
    }

    #[test]
    fn end_session_resets_command_mode_and_is_idempotent() {
        let mut state = DictationModeState::default();
        state.begin_session().unwrap();
        state.set_voice_commands_enabled(true).unwrap();

        state.end_session();
        state.end_session();

        assert!(!state.session_active());
        assert!(!state.voice_commands_enabled());
        assert!(!state.may_interpret_as_command());
    }

    #[test]
    fn second_begin_does_not_replace_an_active_session() {
        let mut state = DictationModeState::default();
        state.begin_session().unwrap();
        state.set_voice_commands_enabled(true).unwrap();

        assert_eq!(
            state.begin_session(),
            Err(DictationModeError::SessionAlreadyActive)
        );
        assert!(state.may_interpret_as_command());
    }
}
