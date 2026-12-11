# Cross-platform dictation design

**Review date:** 3 December 2026  
**Status:** architecture and acceptance baseline; implementation and platform verification remain in progress  
**Repository:** `conz20/Brightdesk-Voice`

## 1. Decision

Build one shared, local-first dictation engine in Brightdesk-Voice and connect it to the ten existing Brightdesk products. Use the operating-system audio stack through CPAL, feed bounded audio to a worker thread, and run speech recognition on the same device through an independently admitted local recogniser and model pack.

The user starts dictation from an explicit product control. The active microphone state remains visible and accessible. The user can stop or cancel at any time. Partial and final transcript events return to the invoking product, which alone decides where text is inserted.

Brightdesk-Voice remains supporting engineering infrastructure, not an eleventh customer product.

## 2. Scope

### Included

- Windows, macOS and Linux desktop microphone capture.
- Input-device discovery, explicit device selection and current-system-default selection.
- User-controlled start, stop and cancel.
- Bounded PCM capture, conversion, resampling and worker hand-off.
- On-device speech recognition with partial/final transcript events where the admitted model supports them.
- Locale and script metadata, language selection, clear unsupported-language states and language-specific evaluation.
- Product-facing API shared by Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace.
- Platform-specific permission, packaging, security, performance and hardware acceptance.

### Not included

- Cloud transcription, remote AI, third-party speech APIs or remote inference.
- Background, always-on or hidden recording; automatic recording on application launch; or automatic recording after a device reconnect.
- Audio, transcript, voice sample, embedding or customer-document upload or persistence.
- Telemetry, analytics, advertising, usage reporting or audio/text in diagnostic logs.
- A standalone customer-facing Voice app, new product, subscription, account, service dependency or paid runtime.
- Voice cloning, voice conversion, speaker identification or sign-language recognition.
- Automatic translation, transliteration or silent language switching.
- A global hotkey or system-wide microphone listener in the first release.

## 3. Cross-platform audio layer

### Backend choice

Use the CPAL 0.18.2 candidate already under review in [PR #30](https://github.com/conz20/Brightdesk-Voice/pull/30). Its platform default audio paths are:

| Platform | Initial backend | Required verification |
|---|---|---|
| Windows | WASAPI | Input enumeration, format negotiation, capture, device changes, privacy blocking and shutdown |
| macOS | CoreAudio | Input enumeration, format negotiation, TCC permission, route changes and shutdown |
| Linux | ALSA default backend | Input enumeration, format negotiation, capture, device changes and distribution-specific permissions |

CPAL 0.18.2 also has optional PipeWire and PulseAudio backends. Do not enable them by default merely because they exist. First verify the ALSA path on the supported Linux distributions and ordinary desktop audio setups. Add an optional backend only when repeatable compatibility evidence shows that it is needed and its additional native dependencies, licences and offline build behavior have been reviewed.

Do not add ASIO, JACK, browser/WebAssembly audio, or real-time scheduling features to the first desktop dictation path without a specific requirement and review.

### Device discovery and selection

- Enumerate input devices only. Playback devices are outside this dictation feature.
- Show a friendly device name but retain an opaque device identity for the session.
- Offer **System default** and a user-selected input device.
- Resolve System default immediately before opening the stream. Re-check that the resolved device still matches before building the stream.
- If the selected device disappears, becomes unavailable or changes incompatibly, stop or fail the current session with an actionable error. Never silently switch to a different explicit device.
- A default-device route change may be reported by the backend. Do not assume that every backend automatically reroutes an existing stream in the same way.
- Device re-enumeration and recovery may be offered after the failed session has been closed. Do not restart capture automatically.

### Microphone permissions

Permission is requested only in response to the user's explicit Start action. Before capture, the control plane checks the platform's permission result where the platform exposes one. A denial must leave capture stopped and explain how to review the operating-system setting; do not loop prompts or try another device to bypass a denial.

| Platform | Permission and packaging requirements |
|---|---|
| Windows 10/11 | Respect Windows Microphone access, app access and **Let desktop apps access your microphone** settings. A desktop application may not appear as a separately selectable Store app. Distinguish a blocked permission from a missing/busy device when the backend can identify the cause. |
| macOS | Include `NSMicrophoneUsageDescription` in the packaged app's `Info.plist`. If App Sandbox is enabled, include the appropriate audio-input/microphone entitlement in the signed target and any process that actually opens the device. Request access at the point of use and handle a later revocation. |
| Linux | Treat access as dependent on the host audio stack, user/device permissions and package sandbox. ALSA does not provide one uniform desktop permission prompt. A future sandboxed package must be designed and tested against its actual portal/audio access path; do not assume a camera portal is a microphone portal or grant broad host sockets as a shortcut. |

The application must not attempt to control or disable the operating-system microphone privacy indicator. The app's own active state is additional feedback, not a replacement for OS indicators.

### Capture callback rules

The real-time callback performs only bounded and predictable work:

1. Convert the supported incoming samples into the agreed PCM representation.
2. Downmix supported interleaved input to mono when required.
3. Write to the preallocated single-producer/single-consumer ring.
4. Update content-free atomic health counters.

It must not allocate, acquire a blocking lock, wait for a worker, access files or the network, log sample data, perform model inference, or build transcript strings. Resampling, voice activity detection, framing and recognition run outside the callback.

All buffers and queues have explicit finite capacities. Overflow is observable through content-free counters and is never allowed to grow memory without limit. A dropped block must not be disguised as a clean recording. Clear scratch buffers and discard unconsumed audio on cancel and after finalization.

The callback must be prevented from writing into a ring after the session has been closed. Stop/cancel/failure cleanup must wait for in-flight callback writes to finish before the worker drains or releases the ring. Preserve the first fatal capture failure even when later cleanup operations also fail.

### Environment-aware local input processing

The intended customer default is **Automatic** local noise handling. The current PR #44 implementation is the first working processing stage in that direction, not the complete environment-adaptive design.

**Current implementation in PR #44**

- Use the pinned standalone `sonora-ns` 0.3.0 WebRTC noise suppressor for mono 16 kHz f32 recognition input.
- Create one persistent processor for each high-level Dictation session with the Low 6 dB suppression level. Its internal noise estimator adapts over the stream; Brightdesk does not change the configured suppression level from frame to frame.
- Convert normalised [-1, 1] microphone samples to Sonora FloatS16 units for analysis/processing and scale output back to normalised f32.
- Assemble 10 ms (160-sample) frames across arbitrary worker chunk boundaries. Process outside the real-time capture callback. On normal stop, flush the final partial frame while preserving the original sample count; on cancellation or terminal automatic timeout, discard unfinalised partial data.
- Keep the microphone capture callback and the one-button dictation lifecycle independent of noise processing. Noise processing never plays warning sounds or changes the listening state.
- The high-level session defaults to Automatic; the explicit session API can select Off. Recognition rates other than 16 kHz currently pass through unchanged.

**Not implemented by this prototype**

- A clean-room detector or automatic bypass of the suppressor. The fixed Low suppressor is currently applied to every 16 kHz session, so clean-speech fidelity must be measured.
- Environment/source classification for typing, impacts, fans, wind, reverberation, radio/TV or competing speakers.
- Automatic switching between suppression strengths, transient-specific filtering, voice isolation, automatic gain control or acoustic echo cancellation.
- A guarantee that overlapping speech, clipping, wind or every sudden noise can be removed. Clipped audio cannot be reconstructed after capture.

**Required next acceptance work**

Test the same licensed speech corpus through dry input and the current Low processor in quiet rooms, soft/quiet speech, steady fans/air-conditioning/traffic, keyboard and impact transients, doors/dishes, TV and overlapping speakers, wind/handling, room echo/reverberation, and transitions between conditions during one session. Measure transcription errors, missing/inserted words, clean-speech degradation, latency, CPU/memory and dropouts. Keep the processor disabled on sample rates or formats not tested. Add other strengths or processing stages only after they pass quiet-speech and word-boundary tests.

All processing must remain local over transient, bounded PCM outside the capture callback. Never upload, record, persist, replay or log customer audio. Do not capture system audio just to provide an echo-cancellation reference. Voice Isolation remains a future explicit user choice backed by a separately approved offline model and licence audit.

Microsoft Voice Access offers no filtering, background-noise removal and voice-isolation choices; it also acknowledges that isolation can struggle in noisy or overlapping-speaker environments. Brightdesk uses these behaviours as design references, not as a claim that the current prototype provides the same set of features.


### Formats and errors

- Negotiate only formats and sample rates actually advertised by the selected device.
- Support the formats implemented by the bounded ingestion path; reject unsupported formats explicitly.
- Keep the input rate and the recogniser's required rate separate. Resampling occurs on the worker with state preserved between blocks.
- Normalize backend errors into Brightdesk-owned typed errors. At minimum distinguish permission denied, no device, device busy, device changed, unsupported configuration, stream invalidated, host/backend failure, resource exhaustion, callback failure and cancellation.
- Treat an xrun/dropout as a degraded-capture event, not as proof the stream is permanently healthy. A later fatal error remains fatal.
- Stop and cancel are idempotent. Finishing a session that never started is rejected. Finalization stops capture before draining the recognition worker.

## 4. Local speech recognition

The provider-neutral `LocalRecognizer` and `LocalRecognitionSession` contracts remain the boundary between audio capture and recognition. A recogniser does not own the microphone, product UI, document insertion target or application lifecycle.

### Runtime candidate status

- **CPAL 0.18.2** remains the current audio-I/O candidate under review in PR #30.
- **Sherpa-ONNX 2.0.3** is the current Rust runtime candidate. Its v2.0.3 source, Rust API, build-script network behavior, and Windows/macOS/Linux x64/AArch64 archive metadata are recorded in the [2.0.3 candidate audit](SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md). It is not admitted or integrated: native archive bytes still need independent verification, full licence/SBOM/security review, an exact lockfile, and a network-blocked offline build.
- The v2.0.3 wrapper defaults to static linking. Its build script can fall back to a `ureq` download if it cannot use a supplied local archive/library. Use a fresh Cargo target directory, a pre-verified archive through `SHERPA_ONNX_ARCHIVE_DIR`, and an independently network-blocked build. The existing archive verifier only understands v2.0.1 shared archives and must not be used for 2.0.3.
- The v2.0.3 Rust result adds Whisper `lang` and optional `lang_probs` metadata. This does not verify language accuracy or provide universal language detection. The API still separates `OnlineRecognizer` streaming from `OfflineRecognizer` utterance recognition.
- The [2.0.1 Rust integration design](SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md) is a historical, version-bound sketch; revalidate all code and configuration against 2.0.3 before writing the adapter.
- The earlier English-only Whisper `tiny.en` baseline remains an evaluation candidate, not the final multilingual design. Streaming and utterance/offline models are separate modes and must only advertise the mode each exact model/runtime pair has passed.
- A model's licence and training-data rights are reviewed separately from the inference library. Do not approve or ship model weights based only on the runtime's licence.

### Model-resource admission

A model pack is eligible only when Brightdesk has recorded:

- Exact model identity, version, source and conversion provenance.
- Model-weight and training-data rights appropriate for Brightdesk distribution and use.
- Supported language tags, scripts, variants and recognition mode, with evidence.
- Exact required files, byte sizes and SHA-256 digests.
- Compatible runtime and native library versions for each target platform/architecture.
- Licence notices, security review and reproducible/offline build or provisioning evidence.
- A trusted signature and a validated manifest before the pack can be enabled.

A research inventory, tokenizer language code, upstream model claim or corpus locale is not recognition evidence. At the time of this design, the project records zero languages as verified or usable-with-limitations. First install must therefore allow the user to choose, skip or add a language later; it must not auto-select a language/model on the basis of unverified inventory data.

## 5. Transcript and product-facing contract

The engine returns ordered events for one session. The detailed renderer-facing command/event shape, Electron trust boundary, segment replacement rules, and product insertion lease are specified in [the version-1 product dictation API](DICTATION-PRODUCT-API.md). The exact native binding and host transport remain implementation choices, but product code must depend only on that shared contract.

- `PermissionRequired` / `PermissionDenied` / `DeviceUnavailable` and other typed startup outcomes.
- `Started` only after the capture session has actually started.
- `PartialTranscript` events with a stable utterance/segment identity and sequence number. A newer partial revises the same provisional segment; it must not be appended as duplicate text.
- `FinalTranscript` for a completed segment. It supersedes that segment's provisional text.
- `Degraded` for content-free capture health changes, such as an xrun.
- `Stopped`, `Cancelled` or `Failed` as one terminal result for the session.

Transcript content is valid Unicode text. Preserve the recogniser's exact native script, diacritics, combining marks, right-to-left ordering and punctuation. Do not silently translate or transliterate. Locale-aware punctuation, capitalization, number formatting and dictionary correction are separate, explicitly tested post-processing policies; English rules must not be applied globally.

The product adapter owns the insertion target. It must insert a final segment once, replace provisional text rather than duplicate it, preserve the user's ability to edit, and never insert text into a different or no-longer-active target. A cancelled session must not commit provisional text. The engine never writes directly into a document, cell, form field, database value or task.

### Ten product integrations

| Product | Initial eligible dictation surfaces |
|---|---|
| Pages | Text insertion points and editable document content |
| Sheets | Selected cell/formula input only when editing is active |
| Decks | Text boxes and speaker notes |
| Notes | Note body and title when editable |
| Database | Focused text fields in the active record/form |
| Forms | Focused response or form-authoring text fields |
| Lists | Item title and editable item details |
| Planner | Task title, description and editable notes |
| To Do | Task title and task notes |
| Workspace | Focused text-entry surfaces in the active workspace |

Each product keeps its own Start/Stop control, visible microphone-active indicator, permission explanation, cancel behavior and insertion policy. Dictation is offered only where a valid editable target exists. The shared engine does not add new products or a separate Voice window.

## 6. Accessibility and interaction

- Start and Stop are explicit, keyboard-operable controls with visible focus and accessible names.
- The active microphone state is visible through text/icon/status, not colour alone, and is announced to assistive technology.
- Permission, no-device, degraded-capture, partial-result and final-result states are not conveyed by animation alone.
- The control remains available while dictating; Escape may cancel where it does not conflict with the host product's editing behavior.
- Reduced-motion settings are respected. Do not depend on sound cues to communicate recording state.
- Focus stays in the invoking product and returns predictably after dialogs. The recogniser must not steal focus or send keystrokes into another application.
- Test keyboard behavior, accessibility tree, screen-reader announcements, contrast, zoom/text scaling and platform-specific microphone privacy indicators.

## 7. Privacy and security invariants

- Microphone capture begins only after an explicit user action and ends on Stop, Cancel, fatal capture failure or application shutdown.
- No microphone stream is created during idle startup, background refresh or product switching.
- Audio is transient and bounded in memory. No raw audio, transcript, voice sample or customer text is persisted by the engine.
- Cancel clears provisional text and in-memory audio that is no longer required. Finalization releases stream, worker, model session and temporary buffers.
- Diagnostics may record timing, counts, platform/backend identifiers and typed error codes only where they do not identify dictated content. Never log audio, transcript text, phonemes or embeddings.
- No network request is made for recognition. No third-party runtime download occurs. Any optional language/model resource acquisition must use Brightdesk-controlled delivery with explicit user initiation, signatures and integrity verification.
- Model resources are disabled until provenance, licence, signature and compatibility validation succeeds.
- The engine must work offline once an approved model/resource is installed.

## 8. Verification and acceptance plan

A passing unit test is necessary but not sufficient. Keep separate evidence for source tests, target builds, native package inspection, real hardware, model quality and product integration.

### Per-platform hardware matrix

| Check | Windows / WASAPI | macOS / CoreAudio | Linux / ALSA |
|---|---:|---:|---:|
| Enumerate built-in and external input devices | Required | Required | Required |
| System-default and explicit-device selection | Required | Required | Required |
| Supported format negotiation and PCM ingestion | Required | Required | Required |
| Permission granted, denied and later revoked/disabled | Required | Required | Required |
| No-device, busy-device and unsupported configuration | Required | Required | Required |
| Device unplug/reconnect and default-device change | Required | Required | Required |
| Xrun/dropout and later fatal callback failure | Required | Required | Required |
| Start, pause, stop, cancel and repeated cleanup | Required | Required | Required |
| Full local microphone-to-transcript path | Required | Required | Required |
| Offline operation after approved resources are installed | Required | Required | Required |

Run the matrix on each OS/architecture that Brightdesk actually packages. At minimum, record the tested OS version, architecture, audio backend, device model/connection, input format/rate/channels, app build SHA and exact test result. A compile on one operating system does not verify the other two.

### Recognition quality and resource checks

For each admitted model/language/mode combination, record:

- Word error rate (WER) and character error rate (CER), where suitable, on a lawfully usable and representative evaluation set.
- Correct handling of Australian English and other named locale variants, names, technical terms, punctuation, numerals and code-switching.
- Time to first partial for streaming models, end-of-utterance/finalization latency, and median/p95 latency.
- Real-time factor, CPU use, peak resident memory, model load time and dropout/overflow counts.
- Exact device, OS, architecture, model files, runtime/native library hashes and evaluation-set provenance.

Do not pool languages or platforms into one success figure. Publish support only for the tested language + model + mode + platform + architecture combination. The guided English microphone acceptance procedure remains a separate live test; the repository's existing procedure limits that test to the owner as the only speaker and uses its fixed phrase. Do not request that live sample until the capture, recogniser, privacy and test-harness gates are ready.

### Automated and regression tests

The automated suite must include:
- Capture callback boundedness and proof that the callback path does not allocate, block, log content or run inference.
- Ring wraparound, full/empty behavior, overflow reporting and resampler state across chunk boundaries.
- Device selection/default resolution, permission and startup failures, device loss, error normalization and terminal-state behavior.
- In-flight callback shutdown races, drain ordering, cancellation and exactly-once finalization.
- Partial-to-final replacement, segment ordering, Unicode and right-to-left transcript preservation, no duplicate insertion and no provisional-text commit after cancel.
- Model manifest signature, path safety, size bounds, digest validation, runtime compatibility and license admission.
- Offline build and offline application operation after resources are installed.

Run the checks with the exact repository-pinned Node.js and Rust versions. CI evidence must be tied to the exact commit under review. A queued workflow, missing job record or source-counted test is not a pass.

## 9. Delivery sequence and current work

1. **Complete audio adapter review:** PR #30 is the current CPAL 0.18.2 implementation branch. Generate `Cargo.lock` with Cargo using the approved toolchain; review the resolved platform-specific dependency trees, native build scripts, licences and security advisories; then compile, test and run Clippy on the exact PR head.
2. **Restore verifiable CI:** PR #34 proposes the current toolchain updates. Resolve the approved no-cost runner allocation without changing billing, using a paid runner, making the repository public or depending on a developer's Mac. Do not mark the audio PR ready until exact-head checks execute.
3. **Complete ASR runtime admission:** the source/API/build-script and release-asset metadata audit for Sherpa-ONNX 2.0.3 is recorded. Finish the remaining native archive hash, SBOM/licence/security, lockfile, offline-build and package-load gates in [the candidate audit](SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md). The historical 2.0.1 integration sketch is not sufficient evidence for 2.0.3. Do not add the dependency or native binaries until admission is complete.
4. **Build a local end-to-end proof:** one supported desktop platform, one approved English model, explicit microphone permission, real capture, worker, local inference, partial/final transcript, and safe cleanup. No network inference or audio persistence.
5. **Complete model and language admission:** evaluate quality and rights before enabling additional languages or streaming modes. Keep unsupported languages visible as unsupported, not falsely marked available.
6. **Repeat hardware acceptance:** Windows, macOS and Linux, then every packaged architecture. Keep failures and limitations visible.
7. **Build and test the product bridge:** implement the version-1 API documented in [DICTATION-PRODUCT-API.md](DICTATION-PRODUCT-API.md), prove one safe reference adapter, then integrate the ten product adapters into their eligible text-entry surfaces. Preserve each product's UI and insertion behavior.
8. **Package and release-gate:** bundle only approved native libraries and model resources, verify signed manifests/notices/hashes, prove offline operation, and test install/update/uninstall. No customer-ready or platform-support claim before its evidence exists.

### Current evidence boundary

As of this review, the main branch has provider-neutral audio and recognition contracts, bounded buffering, worker/session lifecycle code, language research inventories and model-pack validation tooling. PR #30 contains the proposed CPAL adapter but remains draft and uncompiled. The older Sherpa 2.0.1 integration document is a design, not an integrated runtime. No physical microphone-to-real-model transcript path, Windows/macOS/Linux hardware pass, approved customer model pack, ten-product UI integration or customer release has been demonstrated.

This document consolidates the design and acceptance expectations. It does not change runtime dependencies, claim a test pass, approve a model, or authorise release, merge or deployment.

## 10. Reference material

### Microsoft noise-handling references\n\n- [Voice Access noise filtering and environment guidance](https://support.microsoft.com/en-us/accessibility/windows/voice-access/improve-speech-recognition-with-voice-access)\n- [Teams noise suppression levels](https://support.microsoft.com/en-gb/teams/meetings/reduce-background-noise-in-microsoft-teams-meetings)\n- [Windows speech-recognition audio-quality issues](https://learn.microsoft.com/en-us/uwp/api/windows.media.speechrecognition.speechrecognitionaudioproblem?view=winrt-26100)\n\n### Brightdesk source of truth

- [Repository README](../README.md)
- [Architecture](../ARCHITECTURE.md)
- [Roadmap](ROADMAP.md)
- [CPAL 0.18.2 candidate audit](CPAL-0.18.2-CANDIDATE-AUDIT.md)
- [Sherpa-ONNX 2.0.3 candidate audit](SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md)
- [Historical Sherpa-ONNX Rust integration design (2.0.1)](SHERPA-ONNX-RUST-ASR-INTEGRATION-DESIGN.md)
- [Model candidate evaluation](ASR-MODEL-CANDIDATE-EVALUATION.md)
- [Dictation-session lifecycle](DICTATION-SESSION.md)
- [Version-1 product dictation API](DICTATION-PRODUCT-API.md)
- [English microphone acceptance](ENGLISH-MICROPHONE-ACCEPTANCE.md)
- [Threat model](THREAT-MODEL.md)
- [Dependency and licence policy](DEPENDENCY-AND-LICENCE-POLICY.md)

### Upstream platform and runtime references

- [CPAL releases](https://github.com/RustAudio/cpal/releases) and [CPAL 0.18.2 documentation](https://docs.rs/cpal/0.18.2/cpal/)
- [Sherpa-ONNX releases](https://github.com/k2-fsa/sherpa-onnx/releases) and [Rust crate 2.0.3](https://docs.rs/crate/sherpa-onnx/2.0.3)
- [Apple microphone usage description](https://developer.apple.com/documentation/BundleResources/Information-Property-List/NSMicrophoneUsageDescription)
- [Apple microphone/audio-input entitlement](https://developer.apple.com/documentation/BundleResources/Entitlements/com.apple.security.device.microphone)
- [Windows microphone privacy settings](https://support.microsoft.com/en-us/windows/privacy/turn-on-app-permissions-for-your-microphone-in-windows)
- [XDG Desktop Portal documentation](https://docs.flatpak.org/en/latest/portal-api-reference.html)
