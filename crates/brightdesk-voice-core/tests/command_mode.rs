use brightdesk_voice_core::command_mode::{DictationModeError, DictationModeState};

#[test]
fn a_new_state_starts_in_literal_dictation_with_commands_off() {
    let state = DictationModeState::default();

    assert!(!state.session_active());
    assert!(!state.voice_commands_enabled());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn voice_commands_cannot_be_enabled_before_a_session_starts() {
    let mut state = DictationModeState::default();

    assert_eq!(
        state.set_voice_commands_enabled(true),
        Err(DictationModeError::NoActiveSession)
    );
    assert!(!state.voice_commands_enabled());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn a_new_session_starts_with_commands_off_until_explicitly_enabled() {
    let mut state = DictationModeState::default();

    state.begin_session().unwrap();

    assert!(state.session_active());
    assert!(!state.voice_commands_enabled());
    assert!(!state.may_interpret_as_command());

    state.set_voice_commands_enabled(true).unwrap();

    assert!(state.voice_commands_enabled());
    assert!(state.may_interpret_as_command());
}

#[test]
fn turning_voice_commands_off_restores_literal_dictation() {
    let mut state = DictationModeState::default();
    state.begin_session().unwrap();
    state.set_voice_commands_enabled(true).unwrap();

    state.set_voice_commands_enabled(false).unwrap();

    assert!(state.session_active());
    assert!(!state.voice_commands_enabled());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn ending_a_session_always_turns_voice_commands_off() {
    let mut state = DictationModeState::default();
    state.begin_session().unwrap();
    state.set_voice_commands_enabled(true).unwrap();

    state.end_session();

    assert!(!state.session_active());
    assert!(!state.voice_commands_enabled());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn ending_a_session_is_safe_to_repeat() {
    let mut state = DictationModeState::default();

    state.end_session();
    state.end_session();

    assert!(!state.session_active());
    assert!(!state.voice_commands_enabled());
}

#[test]
fn a_second_session_cannot_replace_an_active_session() {
    let mut state = DictationModeState::default();
    state.begin_session().unwrap();
    state.set_voice_commands_enabled(true).unwrap();

    assert_eq!(
        state.begin_session(),
        Err(DictationModeError::SessionAlreadyActive)
    );
    assert!(state.session_active());
    assert!(state.voice_commands_enabled());
}
