# Brightdesk integration compatibility review

**Reviewed:** 18 December 2026  
**Scope:** Brightdesk-Voice, the archived Storytold realtime voice-conversion reference, and the ten approved Brightdesk desktop products.  
**Decision:** the reference material is compatible as documentation and high-level engineering guidance only. No Storytold implementation has been integrated. Brightdesk dictation is not yet connected end to end.

## Executive result

The earlier reference review and licensing changes do not alter runtime behavior and do not add a new dependency. The general engineering observations—bounded audio hand-off, separation of capture from inference, explicit lifecycle handling, and measuring long-session latency/drift—fit the existing Brightdesk-Voice design.

However, this must not be described as a completed feature integration:

- No Storytold source code, model weights, protocol files, assets, or dependencies were copied.
- Brightdesk-Voice's Rust crates provide audio-buffer, worker/session and provider-neutral recognition foundations; they do not yet open a real microphone or run an approved production speech model.
- The product-facing V1 dictation API is a proposed contract. Its own status says that the Electron bridge, native binding and product adapters are not implemented.
- No Brightdesk product has been verified as consuming the Brightdesk-Voice Rust crates or that proposed V1 bridge.

## Why the Storytold project does not plug in directly

The Storytold repository is a voice-conversion prototype: its purpose is to transform incoming speech into another voice. Brightdesk's approved capability is local speech-to-text dictation. These are different model tasks and product behaviors.

The source project is archived, and the reviewed root does not establish a licence for its implementation. Brightdesk's MIT licence cannot grant rights to that upstream material. Keep it as a reference only; do not vendor or add it as a dependency unless its rights holder supplies permission for the exact material.

## Current Brightdesk-Voice implementation boundary

The current main branch contains two Rust crates:

- brightdesk-voice-audio: bounded audio structures, SPSC hand-off, resampling, capture/session contracts and recognition-worker plumbing.
- brightdesk-voice-core: language, PCM, model-capability, transcript and local-recognizer session contracts.

The workspace lockfile currently contains only the two internal Brightdesk crates. CPAL 0.18.2 and Sherpa-ONNX 2.0.3 are documented candidates, not integrated runtime dependencies. There are no approved speech-model weights in this repository.

The V1 product-facing contract describes the intended secure product boundary: a trusted host owns microphone access, a narrow preload API exposes typed commands and transcript events, and the Rust engine handles bounded audio and local recognition. Its contract examples are not an implementation.

## Existing Brightdesk Pages prototype

Pages already contains a separate local dictation proof-of-concept path. The reviewed main source shows:

1. The Pages renderer opens the microphone with getUserMedia after an explicit user action.
2. An AudioWorklet sends short PCM pieces to the Pages renderer, where a phrase segmenter groups speech.
3. The renderer calls a dedicated preload method to pass phrase samples through IPC to a separate utility process.
4. That utility process loads the npm sherpa-onnx package and an English Moonshine model, then returns text to Pages.

This is a product-specific proof-of-concept, not an adapter to the shared Brightdesk-Voice Rust crates. It also differs from the proposed V1 contract, which says the trusted native layer should own microphone capture and that raw PCM must not cross the renderer bridge.

**Compatibility action:** do not run the Pages prototype and a future Brightdesk-Voice microphone capture path in parallel. The shared integration should replace or deliberately migrate the prototype after the Rust/native bridge and model are admitted. Preserve Pages' editor-owned insertion behavior and its existing tests while that change is made.

The Pages README and speech-engine research also describe dictation as not yet implemented or verified for customer use. Its prototype source is not evidence of packaged, multilingual or cross-platform acceptance.

## Other product consumers

The V1 contract names the ten products: Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace. The repository and product-code searches performed for this review did not find uses of brightdesk-voice-audio, brightdesk-voice-core, or a BrightdeskDictationBridgeV1 implementation in those product repositories.

Notes documents local dictation as a gap/research item. The remaining products still require their own adapter and editor-target review. Do not infer integration from the shared contract, a README link, or a product roadmap.

## Required integration sequence

1. **Keep the scope fixed.** Shared infrastructure remains in Brightdesk-Voice; no eleventh product, cloud recognizer, remote API, audio upload, telemetry, or background recording.
2. **Choose one capture owner.** Follow the proposed trusted-native capture boundary. Avoid a second renderer-owned microphone stream when the shared native capture path is introduced.
3. **Complete engine foundations.** Admit and implement the CPAL device adapter, then connect it to the existing bounded ring and coordinated session lifecycle.
4. **Admit one real local recognizer.** Review the exact runtime version, resolved dependency tree, native binaries, model weights, dataset provenance, licences, hashes, offline build and target-platform requirements independently.
5. **Implement the host bridge.** Use typed, versioned commands/events, sender and session ownership checks, content-free errors, cancellation and shutdown handling. Do not expose raw IPC or native implementation details to renderers.
6. **Migrate Pages first.** Preserve Pages' stable editor insertion target, partial/final replacement rules, undo/redo, user-edit protection, Unicode/RTL text, permission messaging and visible microphone state. Remove the old parallel capture/recognition path only after the replacement passes its acceptance tests.
7. **Integrate each remaining product separately.** Sheets cells/formula editor, Decks text objects/notes, Notes page/body, Database and Forms fields, Lists items, Planner tasks, To Do tasks and Workspace text surfaces need product-owned target leases and insertion tests.
8. **Verify all desktop targets.** Run exact-head tests and packaged-app microphone, permission, device-loss, cancellation, shutdown, offline, resource and insertion acceptance on Windows, macOS and Linux. Do not claim success from unit tests or Linux-only checks.

## Compatibility conclusion

- **Reference review and licence documentation:** compatible with Brightdesk and on main.
- **General audio-engineering observations:** compatible with the existing Voice architecture; no copied implementation.
- **Storytold code/model integration:** not performed and not permitted by the current upstream licensing evidence.
- **Shared Voice runtime integration across Brightdesk products:** not complete or verified.
- **Pages integration:** separate local prototype exists, but it is not connected to the shared Voice engine and must be reconciled before claiming shared dictation support.
- **Release readiness:** not approved.

See the product-facing dictation API, the recognition contract, the cross-platform dictation design, and the reference review.
