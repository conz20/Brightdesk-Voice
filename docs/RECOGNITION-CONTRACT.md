# Provider-neutral local recognition contract

**Status:** the base provider-neutral recognition contract is on `main`. The recognizer-reported terminal-timeout event and polling hook are proposed in draft PR #44; production provider support and all Rust verification remain unverified.  
**Crate:** `brightdesk-voice-core`

## Purpose

Define one stable boundary between prepared PCM audio and a local speech-to-text model. Product adapters should depend on this contract rather than a model vendor's API. Device I/O, microphone permissions, UI state, model loading, and actual inference remain separate implementations.

Brightdesk-Voice is shared infrastructure for exactly ten approved products: Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do, and Workspace. This contract does not create another customer product.

## Contract elements

- `LanguageTag` validates regular BCP 47 tag structure and normalises case. It preserves language identity and does not rewrite a specific tag into a macrolanguage. IANA registry membership and deprecated-tag Preferred-Value mapping are checked by the language catalogue, not by this syntax parser.
- `RecognizerCapabilities` records model ID/version, declared language identifiers, supported recognition modes, sample formats, sample rates, channel counts, language-identification capability, and code-switching capability.
- A capability record is rejected unless offline execution is available. Remote-only inference is not an allowed Brightdesk implementation.
- `RecognitionRequest` carries the expected PCM format, inference mode, language preference, minimum detection confidence, and code-switching request.
- An explicit user-selected language always wins. Automatic detection is accepted only when the model declares language identification, the confidence reaches the request's threshold, and the detected tag is in the model's declared language list. Otherwise the result is `NeedsUserSelection`.
- `AudioChunk` borrows caller-owned interleaved PCM samples and enforces a hard 4 MiB payload limit using the actual byte size of F32 or I16 samples. It rejects oversized or empty blocks, mismatched sample representation, incomplete channel frames, and non-finite floating-point samples. It does not copy or persist audio.
- `TranscriptSegment` carries sequence number, partial/final state, optional language metadata, and optional millisecond offsets. Offsets are relative to the beginning of one recognition session's input-audio timeline and must remain stable across audio chunks, utterances, and partial/final updates; they are never per-call offsets or wall-clock inference times. Providers must map native frame positions to this session timeline and leave unavailable boundaries unset rather than fabricating them. Transcript text is returned unchanged; this crate does not translate, transliterate, normalise, or rewrite it.
- `LocalRecognizer` and `LocalRecognitionSession` separate model sessions from audio-device code. Sessions support audio chunks, finish, and idempotent cancellation. Draft PR #44 adds optional `poll_event()` and `RecognitionSessionEvent::AutomaticTimeout` for a terminal continuous-dictation timeout; ordinary phrase endpointing is not a terminal session event. Dropping an active validated session automatically invokes the provider cancellation hook exactly once.
- The feature-gated `testing::NoopRecognizer` accepts an explicit synthetic capability record, counts accepted chunks/frames, stores no samples, and always returns an empty transcript. It exercises session plumbing without model weights and is not a speech recognizer.
- `RecognitionError` provides content-free failure types for unsupported formats/languages, missing or corrupt model resources, load/resource limits, cancellation, and invalid session state.

## Required provider behaviour

A model adapter must:
1. Validate a request against the exact model capability record before opening a session or receiving audio.
2. Accept only the exact sample rate, channel count, PCM representation, and inference mode declared by that model.
3. Return native-script transcript segments with partial/final semantics and language metadata where the model supports it.
4. Never silently override a language selected by the person. It must ask for correction or preserve the user selection when detection is uncertain.
5. Never translate or transliterate speech unless a separate, explicit product action asks for translation.
6. Avoid network access, telemetry, audio logging, transcript persistence, and unbounded audio queues.
7. Release transient audio state on finish/cancel and make repeated cancellation safe. The validated wrapper also invokes cancellation when an active session is dropped.
8. Declare model version, language claims, performance limits, runtime needs, licence status, and offline resource requirements accurately.
9. Where the provider exposes a terminal continuous-dictation inactivity event, report it through `poll_event()` as `RecognitionSessionEvent::AutomaticTimeout`. Do not report ordinary phrase-end silence as a terminal session timeout. Preserve accepted final segments for `finish()`; do not promote unfinished provisional text. If the provider has no native terminal event, do not invent a timeout duration without a separately reviewed and tested adapter policy.

## Language and text preservation

The interface keeps BCP 47 identifiers, including script and region subtags. Specific languages remain distinct from related macrolanguages (for example, Northern Kurdish `kmr` versus Kurdish `ku`, Eastern Mari `mhr` versus Mari `chm`, Bukusu `bxk` versus `luy`, and Northwest Gbaya `gya` versus `gba`). Tagalog `tl` and Filipino `fil` are not merged.

Transcript output is stored in Rust strings without Unicode normalisation or forced direction changes. Product renderers must preserve combining marks, diacritics, tone marks, right-to-left text, and locale-specific punctuation/spacing. Segment language metadata allows code-switch-aware products to retain language boundaries when the selected model supports them.

## Security and privacy

This is a local-only contract. A remote-only model cannot construct a valid capability record. Errors carry no speech data. Audio chunks borrow data for the duration of a call and are not retained by the contract. A provider implementation must remain offline during capture/inference and must not upload audio, transcripts, embeddings, or document content.

Model weights are separate from the Rust crate and require independent source, hash, security, licence, and redistribution review. Do not download arbitrary model resources from a third-party host at ordinary runtime. Approved resources are delivered by the Brightdesk-controlled language-resource process.

## No-op test recognizer

Enable the crate's `test-support` feature to expose `testing::NoopRecognizer`. Supply a capability record in each test rather than relying on a fake global language list. It uses atomic counters only, does not copy or retain PCM data, does not load a model, and returns an empty transcript for every audio block. Its statistics expose only session/chunk/frame counts. It is for automated pipeline tests and must not be presented as a product recognizer.

The CI test command enables all features so these tests are compiled. Normal Brightdesk builds do not enable `test-support` by default.

## Provider session safety and cleanup

Use the safe `LocalRecognizer::start_session` entry point. The raw provider factory lives behind a private, crate-internal backend trait; product crates cannot call it or implement an alternate provider through this internal hook. The public start method validates the request against the recognizer's declared capabilities before invoking the backend.

The validated wrapper rejects further input after a terminal timeout, while a session is finalising, or after it closes. A latched automatic-timeout event can still be finalized exactly once to retrieve accepted final transcript segments. If provider `finish` returns an error, the wrapper marks the session cancelled and calls the provider cleanup hook exactly once. If the wrapper is dropped while active (or unwinding from finalisation), it also cancels the provider. A successful finish does not trigger a second cancellation.

## Limits and unfinished work

This crate is not a recognizer implementation. It does not open microphones, enumerate hardware, resample, perform VAD/endpointing, load model weights, run inference, or integrate a product UI. The terminal-timeout hook in draft PR #44 is only a provider-neutral contract and session-handling path: no production local recognizer currently emits the event, and no platform has verified automatic timeout behavior. It has no model adapter and no approved model weights. The contract contains 31 written core unit tests and seven no-op recognizer integration tests, including session start, bounded audio consumption without retention, empty transcript behavior, finish, cancellation, and preflight rejection. These 38 tests are present on `main` but have not been compiled or executed successfully. The latest main workflow [43425315756](https://github.com/conz20/Brightdesk-Voice/actions/runs/43425315756) is pending with no job record yet. The preceding main run [43424477877](https://github.com/conz20/Brightdesk-Voice/actions/runs/43424477877) has queued job `131882399548` with `runner_id: 0`, no runner name, and zero executed steps. This is a runner-allocation wait, not a Rust test result; the current environment also has no Rust compiler or Cargo.

This work does not establish language coverage. A model's declared language list is not measured quality; each language, locale, platform, and mode requires lawful corpus evaluation and representative native/fluent-speaker review.
