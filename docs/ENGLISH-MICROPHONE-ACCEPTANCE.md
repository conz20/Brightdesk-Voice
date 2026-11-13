# English microphone acceptance

**Status:** test procedure prepared; live microphone acceptance is not ready to run.

## Owner contribution

The project owner only needs to provide one English sample. Do not ask the owner to pronounce, imitate, or record any other language.

Use this exact phrase for the first live smoke test:

> Hello, this is a Brightdesk Voice microphone test. I am speaking clearly at my normal pace.

Say it once at a comfortable, natural pace. No special accent, exaggerated pronunciation, or repeated takes are required.

## Do not request the sample until these gates are complete

- [ ] The CPAL 0.18.2 input adapter is implemented and compiled on the target machine.
- [ ] Device enumeration and explicit microphone selection work.
- [ ] Operating-system microphone permission is handled and denial is reported clearly.
- [ ] An approved offline English recognizer and its exact local model resources are installed and verified.
- [ ] The complete capture-to-recognition path has passed automated tests on the target operating system.
- [ ] The user can visibly start and stop capture.
- [ ] Audio and transcript handling has been verified to remain local and transient.

A fake backend, no-op recognizer, scripted transcript, or Unicode test does not satisfy these gates.

## Live smoke-test sequence

1. Confirm the selected microphone and its permission state.
2. Start capture only after the user deliberately activates the microphone control.
3. Ask the owner to speak the phrase above once.
4. Pass the audio to the local recognizer and display its result in the active test UI.
5. Confirm capture stops, the stream is released, and pending audio buffers are cleared.
6. Record only content-free test outcome, model/runtime version, device class, and timing. Do not save or log the voice recording or dictated text.

The transcript may differ in punctuation or capitalisation. Review the recognised words, dropped/inserted words, start/end truncation, and whether the final result arrives after stopping. Do not mark English or en-AU verified from one smoke-test phrase; use a properly licensed representative evaluation set and measured recognition results for that claim.

## Privacy rules

- The owner sample is optional, user-initiated, visible, and transient.
- Never upload the recording, transcript, or document text.
- Never retain the recording after the live test or add it to a repository, issue, log, or model-training dataset.
- Do not enable telemetry, crash reporting, cloud recognition, or third-party model downloads to conduct this test.
- If the local capture or recognizer path is not ready, do not ask the owner to speak.

## Other languages

The owner is not responsible for non-English speech samples. Evaluate other languages with appropriately licensed recordings, required speaker consent, documented provenance and locale metadata, and qualified native or fluent reviewers where available. Keep each language/locale's evidence and limitations separate.
