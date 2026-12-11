# Local dictation noise-suppression candidate research

**Reviewed:** 11 December 2026  
**Status:** Research only. No dependency or model is admitted by this document.

## Decision direction

Prototype **Sonora 0.3.0** first as the shared local microphone-conditioning candidate for Brightdesk-Voice. It is a pure-Rust port of WebRTC's audio-processing pipeline and provides noise suppression, automatic gain control, high-pass filtering and optional acoustic echo cancellation. Its published crate is BSD-3-Clause licensed, accepts 10 ms PCM frames, and supports common speech sample rates. The documented release date is 7 November 2026.

This is a candidate for measurement, not an approval to ship. The upstream CI matrix does not cover every Brightdesk architecture, and its benchmark numbers are upstream-reported rather than independently reproduced by Brightdesk. The exact dependency graph, source provenance, licence notices, offline build, CPU/memory cost, latency and all target-platform results must be reviewed before adoption.

## Microsoft behaviour to follow

Microsoft Voice Access offers three distinct choices: no filtering, background-noise removal for non-speech sounds, and voice isolation for competing speakers/noise. Microsoft says Voice Isolation works best when the user is the primary speaker with moderate noise; overlapping speakers and very noisy rooms can still cause errors. Microsoft Teams also exposes Auto, Low and High noise-suppression levels, and recommends turning suppression off in very quiet/high-fidelity microphone environments.

Brightdesk should combine the useful ideas into one simpler customer default:

- **Automatic (default):** preserve clean audio; apply the least aggressive tested processing when noise is detected; adapt smoothly as conditions change; return to the clean path when the room quietens.
- **System default:** use the operating-system/device processing without a Brightdesk override.
- **No filtering:** pass the microphone input through without additional Brightdesk suppression.
- **Background-noise reduction:** explicit user override when this processor is supported.
- **Voice Isolation:** optional user-selected capability only after a separate approved offline model and its local privacy/licence review.

Automatic must not imply voice enrolment. Do not store raw voice samples, create a remote voice profile, download third-party models at runtime, or contact a cloud service.

## Candidate comparison

| Candidate | Current evidence | Strengths | Risks / gaps | Position |
|---|---|---|---|---|
| **Sonora 0.3.0** | Pure Rust WebRTC APM port; BSD-3-Clause; released 7 Nov 2026; WebRTC M145 base plus listed later fixes to M156. Upstream lists Linux x86_64, macOS Apple Silicon and Windows x86_64 CI. | Noise suppression, AGC2, high-pass filtering and AEC3 in one Rust pipeline; no required C++ runtime; small 10 ms processing frames; recent stable release. | Young project; CI does not yet demonstrate Windows ARM64, macOS Intel or Linux ARM64; upstream performance figures are not Brightdesk measurements; echo cancellation requires a real render/reference stream. | **First prototype candidate**, pending full audit and cross-platform tests. |
| **nnnoiseless 0.5.2** | Rust RNNoise port; docs.rs lists version 0.5.2. Source RNNoise uses BSD-style terms. | Smaller focused noise-suppression alternative with an included model; useful for a low-resource comparison. | Does not provide Sonora's complete gain-control/echo-cancellation pipeline; quality must be measured against Sonora on the same noise set. Verify exact crate and model notices before distribution. | Benchmark as a fallback/comparison. |
| **DeepFilterNet** | Upstream's latest published release is v0.5.6 (31 Aug 2023); current main-branch Cargo metadata reports 0.5.7-pre. Code is MIT/Apache-2.0. | Deep-learning speech enhancement; Rust implementation and platform release assets are available. | Stable release is old while current source is marked pre-release; optional inference stack includes tract components; verify model-weight provenance/licence, packaging, resource use and offline behavior. | Do not select or pin the pre-release; revisit after a newer stable release and full audit. |
| **Original WebRTC APM (C++)** | Upstream APM documents noise suppression, transient suppression, gain control and echo cancellation. | Mature reference implementation with broad speech-processing functionality. | Adds a native C++ toolchain/runtime and platform packaging burden compared with the pure-Rust Sonora candidate. | Keep as a reference/baseline, not the first Brightdesk implementation. |

## Sonora integration details to respect

The upstream Rust API is suitable for a focused prototype, subject to the normal source/dependency audit:

- `AudioProcessing::builder()` accepts an initial `Config`, capture `StreamConfig` and render `StreamConfig`. The documented default stream is 16 kHz mono, matching the current recognizer request used by the PR #44 integration tests.
- The public recording example processes one 10 ms frame at a time using `process_capture_f32`. The implementation must frame the existing bounded worker stream without changing the real-time microphone callback.
- The API's `NoiseSuppressionLevel` has Low (~6 dB), Moderate (~12 dB), High (~18 dB) and VeryHigh (~21 dB) settings. Those are configured values, not an environmental classifier.
- `AudioProcessing::apply_config()` can selectively reinitialize submodules and explicitly warns that it may cause brief audio artefacts. Do not switch configuration on every noisy frame or reinitialize the pipeline whenever a short sound occurs. A Brightdesk Automatic policy must use a persistent processor and a separately tested smooth transition strategy, or an upstream runtime control that does not reset processing state.
- Echo cancellation requires matching render/playback reference frames to be sent to `process_render_f32`. Dictation must not capture system output just to feed AEC. Keep AEC disabled where the host cannot lawfully and safely supply the actual render reference.
- The upstream example includes file writers only to demonstrate the algorithm. Brightdesk must not include its recording/replay behavior in the customer product.

This API evidence narrows the prototype: first benchmark a persistent moderate noise-suppression pipeline at the same 16 kHz mono worker boundary, alongside the dry input. Only add automatic dry/processed blending or dynamic strength changes after tests show that the chosen transition does not cut syllables, create pumping, or reset internal state. The candidate's internal noise estimates are not yet exposed as a Brightdesk quality event; do not claim the processor can classify every environmental source.

## Required processing design

The processing layer belongs between bounded microphone capture and resampling/recognition, outside the real-time capture callback. It must process bounded frames and preserve sample timing.

1. **Quiet/clean room:** do not over-process. Avoid pumping, metallic artefacts, speech gating, clipped consonants and chopped word endings.
2. **Steady background:** reduce fans, air conditioning, road noise and machinery using the lightest level that improves measured recognition.
3. **Short transients:** test typing, tapping, knocks, doors, bangs, dishes and handling sounds. Do not attenuate a transient if doing so clips a speech onset or consonant.
4. **Competing voices/media:** test television, radio and nearby speakers. Do not claim reliable speaker separation unless a dedicated local voice-isolation model passes overlap tests.
5. **Wind, handling and room sound:** test wind bursts, rubbing/handling noise, echo and reverberation independently; a general noise suppressor may not solve every case.
6. **Changing conditions:** use evidence-based hysteresis and smooth transitions. Do not switch filter strength on every individual frame or pause/restart dictation when the environment changes.
7. **Quiet speech and silence:** preserve low-volume speech. Silence and empty recognition results are normal; a true no-signal finding must come from microphone/audio analysis, not the absence of words.
8. **Clipping:** show a calm input-level hint. Processing cannot reconstruct speech already destroyed by clipping.
9. **Uncertain classification:** prefer conservative reduction or unchanged audio over aggressive suppression that risks deleting speech.
10. **Privacy:** all processing runs on-device over transient bounded PCM. No recordings, replay, uploads, telemetry or audio-containing logs.

Do not choose numerical thresholds or automatic switching timers until the target models and hardware have been measured.

## Acceptance matrix before enabling Automatic

Run the same fixed, licence-cleared speech and noise test set through unfiltered audio, System default, each supported suppression level and the proposed Automatic policy. Include:

- Quiet room and quiet/soft speech.
- Steady fan, air conditioning, traffic and machinery.
- Keyboard, mouse, taps, knocks, doors, bangs and dishes.
- TV/radio and one or more competing speakers, including overlapping speech.
- Wind, microphone rubbing/handling, room echo and reverberation.
- Abrupt transitions between quiet and noisy conditions during a single dictation session.
- Different microphone types, distances, input levels, sample rates and channel counts.
- Speech onset/offset, plosives, sibilants, low-energy words, accents and supported languages.

Measure transcription error/word preservation, missed/inserted words, speech naturalness, latency, CPU/memory, stream dropouts and false quality warnings. Require no session interruption, no audio warning sounds, no false no-signal warning on ordinary silence, and no regression on clean-room speech. Run acceptance separately on Windows, macOS and Linux for every advertised architecture.

## Integration limits and next steps

- PR #44 currently transports content-free quality snapshots and tests that changing snapshots do not stop dictation. It does not yet contain a denoiser or automatic environment classifier.
- PR #42's microphone adapter is separate. Add the processor only after that capture boundary and exact Cargo lockfile are available.
- Prototype Sonora's noise-suppression and gain-control stages first. Keep echo cancellation disabled unless the owning product can supply the matching render/reference samples; do not capture system audio as a workaround.
- Compare Sonora with nnnoiseless on the same corpus and target devices. If neither preserves quiet speech while improving noisy conditions, evaluate a dedicated speech-enhancement model under a separate model-pack/licence audit.
- Admit no candidate until all dependencies, source revisions, model weights, notices, build scripts, offline packaging and target tests are complete.

## References

- [Microsoft Voice Access: improve speech recognition and noise filtering](https://support.microsoft.com/en-us/accessibility/windows/voice-access/improve-speech-recognition-with-voice-access)
- [Microsoft Teams: background-noise suppression levels](https://support.microsoft.com/en-gb/teams/meetings/reduce-background-noise-in-microsoft-teams-meetings)
- [Microsoft speech-recognition audio-quality categories](https://learn.microsoft.com/en-us/uwp/api/windows.media.speechrecognition.speechrecognitionaudioproblem?view=winrt-26100)
- [Sonora repository and platform matrix](https://github.com/dignifiedquire/sonora)
- [Sonora 0.3.0 API and frame contract](https://docs.rs/sonora/0.3.0/sonora/)
- [Sonora 0.3.0 release metadata](https://docs.rs/crate/sonora/0.3.0)
- [nnnoiseless 0.5.2 API](https://docs.rs/nnnoiseless/0.5.2/nnnoiseless/)
- [DeepFilterNet repository](https://github.com/Rikorose/DeepFilterNet)
- [DeepFilterNet releases](https://github.com/Rikorose/DeepFilterNet/releases)
- [WebRTC Audio Processing Module](https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/g3doc/audio_processing_module.md)
