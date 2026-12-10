use brightdesk_voice_core::dictation_button::{
    DictationButtonAction, DictationButtonState,
};

#[test]
fn button_starts_off() {
    assert_eq!(DictationButtonState::default(), DictationButtonState::Off);
}

#[test]
fn one_click_from_off_requests_start_and_shows_starting() {
    let mut state = DictationButtonState::Off;

    assert_eq!(state.click(), DictationButtonAction::Start);
    assert_eq!(state, DictationButtonState::Starting);
    assert!(!state.is_listening());
}

#[test]
fn second_click_during_start_is_ignored() {
    let mut state = DictationButtonState::Off;
    assert_eq!(state.click(), DictationButtonAction::Start);

    assert_eq!(state.click(), DictationButtonAction::NoOp);
    assert_eq!(state, DictationButtonState::Starting);
}

#[test]
fn confirmed_start_changes_button_to_listening() {
    let mut state = DictationButtonState::Off;
    state.click();

    assert!(state.on_started());
    assert_eq!(state, DictationButtonState::Listening);
    assert!(state.is_listening());
}

#[test]
fn click_while_listening_requests_stop_on_the_same_button() {
    let mut state = DictationButtonState::Off;
    state.click();
    state.on_started();

    assert_eq!(state.click(), DictationButtonAction::Stop);
    assert_eq!(state, DictationButtonState::Stopping);
}

#[test]
fn repeated_click_during_stop_is_ignored() {
    let mut state = DictationButtonState::Off;
    state.click();
    state.on_started();
    assert_eq!(state.click(), DictationButtonAction::Stop);

    assert_eq!(state.click(), DictationButtonAction::NoOp);
    assert_eq!(state, DictationButtonState::Stopping);
}

#[test]
fn confirmed_stop_returns_the_same_button_to_off() {
    let mut state = DictationButtonState::Off;
    state.click();
    state.on_started();
    state.click();

    assert!(state.on_stopped());
    assert_eq!(state, DictationButtonState::Off);
}

#[test]
fn start_failure_cancel_failure_or_shutdown_resets_button_to_off() {
    for initial in [
        DictationButtonState::Starting,
        DictationButtonState::Listening,
        DictationButtonState::Stopping,
    ] {
        let mut state = initial;
        state.on_terminal();
        assert_eq!(state, DictationButtonState::Off);
    }
}

#[test]
fn stale_started_or_stopped_events_cannot_change_unrelated_state() {
    let mut state = DictationButtonState::Off;

    assert!(!state.on_started());
    assert!(!state.on_stopped());
    assert_eq!(state, DictationButtonState::Off);
}
