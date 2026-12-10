use brightdesk_voice_core::dictation_toggle::{
    DictationToggleAction, DictationToggleState,
};

#[test]
fn a_new_toggle_starts_off_and_does_not_interpret_commands() {
    let state = DictationToggleState::default();

    assert!(!state.is_active());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn the_first_button_press_turns_dictation_on() {
    let mut state = DictationToggleState::default();

    assert_eq!(state.toggle(), DictationToggleAction::StartDictation);
    assert!(state.is_active());
    assert!(state.may_interpret_as_command());
}

#[test]
fn the_second_button_press_turns_dictation_off() {
    let mut state = DictationToggleState::default();
    state.toggle();

    assert_eq!(state.toggle(), DictationToggleAction::StopDictation);
    assert!(!state.is_active());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn repeated_button_presses_alternate_on_and_off() {
    let mut state = DictationToggleState::default();

    let actions = [
        state.toggle(),
        state.toggle(),
        state.toggle(),
        state.toggle(),
    ];

    assert_eq!(
        actions,
        [
            DictationToggleAction::StartDictation,
            DictationToggleAction::StopDictation,
            DictationToggleAction::StartDictation,
            DictationToggleAction::StopDictation,
        ]
    );
    assert!(!state.is_active());
}

#[test]
fn stopping_after_a_startup_or_runtime_failure_resets_the_same_toggle() {
    let mut state = DictationToggleState::default();
    assert_eq!(state.toggle(), DictationToggleAction::StartDictation);

    state.stop();

    assert!(!state.is_active());
    assert!(!state.may_interpret_as_command());
}

#[test]
fn commands_are_only_considered_during_the_active_dictation_session() {
    let mut state = DictationToggleState::default();

    assert!(!state.may_interpret_as_command());
    state.toggle();
    assert!(state.may_interpret_as_command());
    state.toggle();
    assert!(!state.may_interpret_as_command());
}
