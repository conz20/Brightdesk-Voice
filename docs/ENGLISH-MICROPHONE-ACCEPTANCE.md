# English microphone acceptance

**Status:** test procedure prepared; live microphone acceptance is not ready to run.

## Owner contribution

The project owner will be the **only person speaking in the live guided microphone test**. Do not ask the owner to involve another speaker, pronounce or imitate another language, or find other people to record samples.

Use this exact English phrase for all three guided pace attempts:

> Hello, this is a Brightdesk Voice microphone test. I am testing clear speech recognition.

The phrase is deliberately neutral: it does not mention a speaking speed, so it remains the same at every pace.

## One speaker, three guided speaking speeds

The test operator must guide the owner through three labelled attempts, using the same microphone, phrase, device position, and ordinary conversational volume:

1. **Normal — baseline:** Ask the owner to say the phrase at their usual, comfortable conversational speed. Measure and record the actual speaking rate in words per minute (WPM).
2. **Slow — comparison:** Tell the owner: “Now say the exact same phrase a little slower than your usual pace. Keep it natural and clear; do not stretch words.” Measure the actual WPM.
3. **Fast — comparison:** Tell the owner: “Now say the exact same phrase a little faster than your usual pace. Keep it clear and comfortable; do not rush.” Measure the actual WPM.

The owner should never be pressured to hit an arbitrary universal WPM target. Classify each attempt from the measured speech rate relative to that owner's normal baseline, and show both the requested label and the measured WPM. As a guide, aim for a clearly slower and clearly faster attempt (roughly 15–25% either side of the baseline where comfortable); if the measured rates do not separate clearly, report that comparison as inconclusive rather than pretending it did.

Allow a short rest between attempts. If the owner asks to stop, stop immediately. Do not require repeated takes simply to force a target speed. Do not infer that a person's natural speaking speed is incorrect.

### How speaking speed is measured

The fixed phrase contains **14 reference words**. Calculate the pace from those 14 words and the time between the first spoken word's onset and the final spoken word's end:

- **WPM = 14 × 60,000 ÷ utterance duration in milliseconds.**
- Use reliable recogniser word/utterance timestamps or a verified voice-activity boundary for the start and end offsets.
- The recognition bridge now exposes a helper that aggregates the earliest start and latest end across transcript segments from one attempt. Every segment must carry both timestamps on the same session-relative input-audio timeline. The origin is the start of that recognition session and must not reset at audio-chunk, utterance, or partial/final boundaries; it is not wall-clock inference time. Missing timing makes the pace result unavailable instead of guessing.
- The reference phrase count remains fixed at 14 even when a transcript has insertions or omissions. Recognition quality and measured pace remain separate results.
- Do not count words from the recognised transcript to calculate WPM. Dropped or inserted words must affect the recognition result, not the speaking-rate measurement.
- Compare SLOW and FAST against this speaker's own NORMAL baseline. A change of at least 15% in the requested direction is distinct; a smaller change or a change in the opposite direction is inconclusive.
- Show the requested label, measured WPM, normal baseline WPM, and percentage difference. Keep each attempt's result separate.
- Retain only the content-free pace measurements needed for comparison. Do not retain the recording or transcript.

For each attempt, compare the recognised words with the exact reference phrase. Report omissions, insertions, substitutions, start/end clipping, punctuation, and recognition latency separately for each labelled speed. Keep the three results separate; an overall average must not conceal a weak result at one speed.

The same speaker may naturally speed up or slow down within a sentence. After the three controlled attempts, a separate optional mixed-pace check may assess natural pace changes within one utterance. Do not confuse this optional check with the three labelled pace comparisons.

## Broader model evaluation

The owner's three attempts are a controlled, single-speaker smoke test, not proof of general accuracy across people, accents, or languages. Before making broader performance claims, evaluate properly licensed and consented speech recordings from a representative speaker set. Include naturally slower, typical, and faster speech, changes of pace within an utterance, and report results by rate group as well as overall. Synthetic tempo changes are supplementary diagnostics only; they do not replace naturally spoken evaluation audio.

Check that pauses, word endings, short function words, numbers, and punctuation are not routinely lost at slower, faster, or changing rates. Use properly licensed and consented recordings with documented timing/rate metadata where available. If audio quality or model confidence is insufficient, report uncertainty clearly rather than silently dropping words.

## Do not request the sample until these gates are complete

- [ ] The CPAL 0.18.2 input adapter is implemented and compiled on the target machine.
- [ ] Device enumeration and explicit microphone selection work.
- [ ] Operating-system microphone permission is handled and denial is reported clearly.
- [ ] An approved offline English recognizer and its exact local model resources are installed and verified.
- [ ] The complete capture-to-recognition path has passed automated tests on the target operating system.
- [ ] The user can visibly start and stop capture.
- [ ] Audio and transcript handling has been verified to remain local and transient.

A fake backend, no-op recognizer, scripted transcript, or Unicode test does not satisfy these gates.

## Live guided test sequence

1. Confirm the selected microphone and its permission state.
2. Explain that the owner is the only live speaker and that there will be three labelled attempts: normal, slow, and fast.
3. Start capture only after the owner deliberately activates the microphone control.
4. Give one pace instruction at a time, wait for the owner's readiness, then present the exact phrase above.
5. Capture the normal baseline, followed by the slow and fast comparisons. Measure actual WPM for every attempt and display the requested label beside the measured rate.
6. Pass each audio sample to the local recognizer and show each result separately in the active test UI.
7. Confirm capture stops, the stream is released, and pending audio buffers are cleared.
8. Record only content-free test outcome, model/runtime version, device class, pace label, measured rate, and timing. Do not save or log the voice recording or dictated text.

The transcript may differ in punctuation or capitalisation. Review the recognised words, dropped/inserted words, start/end truncation, and whether the final result arrives after stopping. Do not mark English or en-AU verified from this three-attempt single-speaker smoke test; use a properly licensed representative evaluation set and measured recognition results for that claim.

## Privacy rules

- The owner sample is optional, user-initiated, visible, and transient.
- The owner is the only person asked to speak during the live guided test.
- Never upload the recording, transcript, or document text.
- Never retain the recording after the live test or add it to a repository, issue, log, or model-training dataset.
- Do not enable telemetry, crash reporting, cloud recognition, or third-party model downloads to conduct this test.
- If the local capture or recognizer path is not ready, do not ask the owner to speak.

## Other languages

The owner is not responsible for non-English speech samples. Evaluate other languages with appropriately licensed recordings, required speaker consent, documented provenance and locale metadata, and qualified native or fluent reviewers where available. Keep each language/locale's evidence and limitations separate.
