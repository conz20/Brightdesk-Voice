# Local dictation noise-suppression candidate research

**Reviewed:** 11 December 2026  
**Status:** A low-level Sonora noise-suppression prototype is integrated on draft PR #44. It is not approved for production. Exact-head compilation, Cargo lockfile regeneration, dependency/security review, clean-speech testing and cross-platform microphone acceptance remain outstanding.

## Decision direction

Use **sonora-ns 0.3.0** as the first local noise-suppression prototype. This is the standalone pure-Rust WebRTC noise-suppression sub-crate, not the complete Sonora Audio Processing Module. Brightdesk pins `sonora-ns = 0.3.0`; its direct dependencies are `sonora-fft` and `sonora-simd`, with `cpufeatures` and `libc` in the transitive dependency graph. The release uses 10 ms frames of 160 samples at 16 kHz and exposes four suppression strengths.

PR #44 now wires a persistent `sonora-ns::NoiseSuppressor` into the recognition worker at the 16 kHz mono f32 boundary. The prototype uses the low 6 dB suppression level, converts Brightdesk's normalised [-1, 1] samples to the suppressor's FloatS16 scale and back, and assembles frames across arbitrary worker chunk boundaries. The microphone callback remains unchanged. This is a measured-prototype step, not an approval to ship: the Cargo lockfile has not been generated or validated by Cargo, tests have not run, and there are no independent Brightdesk clean-speech/noise benchmarks or hardware results.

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
| **Sonora `sonora-ns` 0.3.0** | Standalone pure-Rust WebRTC noise-suppression sub-crate; BSD-3-Clause; published 7 Nov 2026; MSRV 1.91. | Wiener-filter noise reduction, noise estimation and voice-activity analysis; four fixed strengths; no C++ runtime; 10 ms frames at 16 kHz. | It is not the full APM: no AEC, AGC or high-pass stage in this integration. It does not expose a Brightdesk-ready environment classifier or dynamic suppression-strength control. Upstream benchmark results are not Brightdesk measurements. | **Integrated prototype on PR #44**, not production-approved. |
| **nnnoiseless 0.5.2** | Rust RNNoise port; docs.rs lists version 0.5.2. Source RNNoise uses BSD-style terms. | Smaller focused noise-suppression alternative with an included model; useful for a low-resource comparison. | Does not provide Sonora's complete gain-control/echo-cancellation pipeline; quality must be measured against Sonora on the same noise set. Verify exact crate and model notices before distribution. | Benchmark as a fallback/comparison. |
| **DeepFilterNet** | Upstream's latest published release is v0.5.6 (31 Aug 2023); current main-branch Cargo metadata reports 0.5.7-pre. Code is MIT/Apache-2.0. | Deep-learning speech enhancement; Rust implementation and platform release assets are available. | Stable release is old while current source is marked pre-release; optional inference stack includes tract components; verify model-weight provenance/licence, packaging, resource use and offline behavior. | Do not select or pin the pre-release; revisit after a newer stable release and full audit. |
| **Original WebRTC APM (C++)** | Upstream APM documents noise suppression, transient suppression, gain control and echo cancellation. | Mature reference implementation with broad speech-processing functionality. | Adds a native C++ toolchain/runtime and platform packaging burden compared with the pure-Rust Sonora candidate. | Keep as a reference/baseline, not the first Brightdesk implementation. |

## Integrated `sonora-ns` prototype details

PR #44 uses the standalone low-level `sonora-ns` crate rather than the complete `sonora` Audio Processing Module:

- Construct one persistent `NoiseSuppressor` per active recognition session with `NsConfig { target_level: SuppressionLevel::K6dB }`.
- Feed exactly 160 mono samples at a time (10 ms at 16 kHz) to `analyze()` followed by `process()`.
- The suppressor works in WebRTC FloatS16 units. Brightdesk capture and recognition use normalised float PCM, so the adapter scales each sample by 32768 before analysis/processing and divides by 32768 afterwards.
- The worker joins arbitrary ring/resampler chunk boundaries into full frames and flushes a final partial frame on normal stop without extending the transcript's audio duration. On cancel or terminal automatic timeout, pending partial audio is discarded.
- The processor and its bounded scratch buffer run outside the real-time capture callback. The worker clears temporary audio after use and drops the session's estimator state on finish/cancel.
- Current `Automatic` is a persistent low-strength suppressor whose internal noise estimate adapts over time. It does **not** yet detect a clean room and bypass processing, classify every sound source, switch between strengths, or provide voice isolation. It may change clean speech as well as noise; clean-speech fidelity must be measured before production approval.
- The processing is enabled in the high-level `DictationSession::open()` path for 16 kHz recognition. Other recognition rates keep the original unprocessed path. `open_with_noise_processing_mode(..., Off)` is available for explicit bypass; the lower-level worker constructor remains Off by default.

The complete `sonora` API and its optional AGC/AEC features are not used here. Echo cancellation remains disabled; never capture system audio to satisfy an echo-cancellation reference input.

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

- PR #44 now integrates the `sonora-ns` 0.3.0 low-level suppressor in the high-level dictation path for 16 kHz mono recognition; it also retains the typed quality-snapshot path and changing-environment lifecycle tests.
- The lockfile now records registry sources and checksums using the official crates.io index, including `cpufeatures` 0.3.2 (published 9 December 2026). It was updated without Cargo and must still be regenerated/verified by the pinned Rust 1.100.1 toolchain.
- The prototype uses only the low 6 dB suppression stage. It does not provide AGC, AEC, a separate transient filter, a full voice-isolation feature, a speech/noise classifier, or automatic dry/processed switching. Keep these as separately audited and tested work.
- Compare the integrated Sonora suppressor against dry audio and `nnnoiseless` on the same corpus and target devices. If the low-level processor alters clean or quiet speech, reconsider its default before production approval.
- Keep echo cancellation disabled unless the owning product can supply matching render/reference samples; do not capture system audio as a workaround.
- Compare Sonora with nnnoiseless on the same corpus and target devices. If neither preserves quiet speech while improving noisy conditions, evaluate a dedicated speech-enhancement model under a separate model-pack/licence audit.
- Admit no candidate until all dependencies, source revisions, model weights, notices, build scripts, offline packaging and target tests are complete.

## References

- [Microsoft Voice Access: improve speech recognition and noise filtering](https://support.microsoft.com/en-us/accessibility/windows/voice-access/improve-speech-recognition-with-voice-access)
- [Microsoft Teams: background-noise suppression levels](https://support.microsoft.com/en-gb/teams/meetings/reduce-background-noise-in-microsoft-teams-meetings)
- [Microsoft speech-recognition audio-quality categories](https://learn.microsoft.com/en-us/uwp/api/windows.media.speechrecognition.speechrecognitionaudioproblem?view=winrt-26100)
- [Sonora source repository](https://github.com/dignifiedquire/sonora)
- [sonora-ns 0.3.0 API and frame contract](https://docs.rs/sonora-ns/0.3.0/sonora_ns/)
- [sonora-ns 0.3.0 crate metadata](https://crates.io/crates/sonora-ns/0.3.0)
- [Sonora BSD-3-Clause licence](https://github.com/dignifiedquire/sonora/blob/main/LICENSE)
- [nnnoiseless 0.5.2 API](https://docs.rs/nnnoiseless/0.5.2/nnnoiseless/)
- [DeepFilterNet repository](https://github.com/Rikorose/DeepFilterNet)
- [DeepFilterNet releases](https://github.com/Rikorose/DeepFilterNet/releases)
- [WebRTC Audio Processing Module](https://webrtc.googlesource.com/src/+/refs/heads/main/modules/audio_processing/g3doc/audio_processing_module.md)
