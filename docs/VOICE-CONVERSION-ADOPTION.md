# Local voice-conversion adoption and integration plan

**Status:** opt-in local RVC implementation, model-consent workflow and installer staging helper are in place on draft PR #68; native build, installer and hardware acceptance gates remain open.  
**Scope:** an optional, fully local audio-to-audio voice-conversion capability for the ten existing Brightdesk products.  
**Owner direction:** keep this separate from speech-to-text dictation.

## Decision and separation

Brightdesk-Voice currently owns shared local audio and speech-to-text dictation infrastructure. RVC voice conversion is a different operation: it transforms an input audio stream into a converted audio stream. It does not produce transcript segments and must not implement, replace, or be routed through `brightdesk-voice-core::LocalRecognizer`.

The conversion engine will be a separate subsystem within the existing Brightdesk-Voice shared infrastructure, not a new customer product. The ten consumer applications remain Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace.

Existing dictation contracts, microphone lifecycle behavior, transcript events, language selection and transcript-insertion leases must remain backward compatible. Conversion must have its own typed request, session lifecycle, errors, model admission and IPC channels. The renderer must never receive raw PCM, native handles, model paths or file contents.

## Source and licensing decisions

### Do not reuse the archived Storytold prototype

The archived `storytold/realtime-voice-conversion` repository remains reference-only. Its reviewed root had no licence declaration, so Brightdesk has no established permission to copy or redistribute its implementation, model assets or dependencies. No Storytold source, model, data, asset, protocol file or dependency is approved for import.

### Candidate implementation

The separate candidate reviewed for this work is:

- Project: [MosRat/vocal-fast-rs](https://github.com/MosRat/vocal-fast-rs)
- Reviewed tag: `v0.4.1`
- Exact reviewed commit: `5ffc3637f27af1cf74f57394a81a1096106adc48`
- Source-code licence at that revision: MIT

The MIT licence covers that project's licensed source code only. It does not grant rights to any RVC checkpoint, HuBERT or RMVPE weights, retrieval/index files, reference voice, training data, or other external assets. Each model and auxiliary artifact needs its own exact provenance, licence and redistribution assessment. No external model weights are to be copied into Brightdesk repositories or installers as part of this adoption.

The upstream runtime's default feature set enables `model-import`, which includes HTTP-based model retrieval. Any Brightdesk dependency must explicitly disable default features and must not enable model-import, remote providers, Tauri, OBS, DirectML, TensorRT or CUDA in the initial CPU-only adoption. Models are to be selected from local files through a trusted Brightdesk flow; no model download or network request is permitted in the conversion path.

### CPU backend build constraint

The candidate's `vocal-cpu` native backend is not a drop-in pure-Rust build. Its build script requires a provisioned standalone oneDNN SDK and links the oneDNN runtime. That native SDK, its exact version, hashes, licence notices, security review and deployment strategy must be resolved for Windows, macOS and Linux before the CPU backend can be treated as a supported portable option.

The build must fail clearly when the approved local SDK is missing. Do not introduce a machine-specific absolute path, fetch native archives during ordinary application build/runtime, silently fall back to GPU backends, or claim support based only on a metadata-only build. The candidate's full crate and transitive dependency closure must be minimised and audited before source is imported.

## Exact-head hosted verification — 19 December 2026

The conversion bridge commit `9358ce6ee9dfd7a4a775e854b73c4829bd0d4333` passed GitHub-hosted workflow [#50435944926](https://github.com/conz20/Brightdesk-Voice/actions/runs/50435944926):

- Node.js validation and bridge suite: **186 passed, 0 failed**.
- Shared Rust workspace: **264 passed, 0 failed**.
- Native-host Rust tests: **9 passed, 0 failed**.
- Formatting for both Rust workspaces passed.
- Clippy for the shared workspace and native host passed with warnings denied.
- The native-host release executable built successfully offline using the generated lockfile.
- Validation evidence artifact: [#17287937647](https://github.com/conz20/Brightdesk-Voice/actions/runs/50435944926).

This evidence validates the current shared/native-host repository baseline and the conversion bridge's Node tests. It does **not** validate an RVC runtime, actual voice conversion, real audio I/O, model loading, or cross-platform conversion. The workflow target was GitHub-hosted Ubuntu; platform-specific CPU inference remains separately unverified.

## Implemented bridge foundation — 19 December 2026

Draft PR [#68](https://github.com/conz20/Brightdesk-Voice/pull/68) now adds a separate V1 conversion bridge alongside (not inside) the existing dictation bridge:

- `@brightdesk/voice/conversion` defines an exact-key start request, opaque locally approved model IDs, validated input/output device choices and audio formats, and a content-free ordered event stream.
- `@brightdesk/voice/electron/conversion-main` registers fixed conversion-only IPC channels, rechecks locally approved model IDs in the trusted main process, binds a session to the exact originating WebContents, and cancels on owner navigation/destruction or host disposal.
- `@brightdesk/voice/electron/conversion-preload` exposes only `window.brightdeskVoiceConversion`; it does not expose raw IPC, PCM, audio buffers, model paths, voice samples or arbitrary native handles.
- ESM, CommonJS and TypeScript package exports are included. Regression tests cover request validation, event ordering, model admission, sender ownership, cancellation, invalid-event rejection and package exports.

The branch now includes an **opt-in** `rvc-cpu` native-host implementation pinned to `MosRat/vocal-fast-rs` at `5ffc3637f27af1cf74f57394a81a1096106adc48`. All upstream dependencies use `default-features = false`; the runtime's `model-import` feature and its network dependencies are not activated. The native process receives the local model directory only through the trusted main-process environment, scans that directory, matches an opaque model ID to a supported local model artifact, loads it, then opens a duplex stream and bounded conversion worker. The dictation API remains a separate contract.

Exact-head GitHub Actions run #50498493251 is still building the pinned oneDNN THREADPOOL SDK; the optional `rvc-cpu` compile, feature tests, Clippy, release build and runtime staging have not yet produced passing evidence. The trusted Electron voice manager and local model library now populate the approved model-ID set only after explicit licence-rights and source-voice-permission acknowledgements. No model weights are bundled or downloaded. Keep customer controls disabled until a model-backed conversion, packaged-runtime launch, product-level start/stop/cancel and physical microphone/speaker acceptance all pass.

## Intended Brightdesk architecture

1. **Product-owned controls.** Each product provides its own Voice Conversion controls, explicit Start/Stop/Cancel actions, input and output device selection, conversion-active indicator, and settings. A product may hide or disable conversion when its current workflow does not support audio output.
2. **Trusted local host.** The Electron main process owns the conversion session and launches only the packaged Brightdesk native host through the existing bounded, shell-free process boundary. Exact sender/frame ownership and fixed IPC channels are required.
3. **Separate conversion API.** Add a versioned audio-to-audio contract with model identity, input/output formats, device choices, lifecycle state and bounded performance/error metadata. Do not reuse the ASR transcript schema or change its event meanings.
4. **Audio I/O.** Reuse only suitable Brightdesk-owned bounded audio primitives after review. Conversion needs both explicit input capture and output rendering. The current microphone-only capture path or device-enumeration prototype alone is not a complete duplex conversion graph.
5. **RVC adapter.** Wrap the pinned, audited CPU runtime behind a Brightdesk-owned provider-neutral conversion interface. Validate sample rates, channel counts, frame alignment, maximum block sizes and finite output. Inference must never run in the audio callback.
6. **Local model admission.** Require a user-selected local model path, verify the artifact set and SHA-256 values, reject unsafe paths/symlinks and malformed or oversized packages, and retain model source/licence/author/architecture metadata. Require the user to confirm that they have rights to use the model and any source/reference voice.
7. **Resource and lifecycle controls.** Keep queues and scratch buffers bounded; support device loss, back-pressure, start failure, cancellation, shutdown and model-load errors. Stop/cancel must promptly release capture and render streams and clear transient audio buffers.
8. **No content egress.** Audio, converted output, voice samples and model files remain local. No telemetry, analytics, crash reporting, cloud inference, remote model import, audio logging, automatic recording or background microphone capture.

## Consent, safety and user experience

- Conversion starts only after a clear user action and operating-system microphone permission.
- Show an unmistakable active-input and output/conversion state, with immediate Stop and Cancel controls.
- Do not impersonate a real person or convert another person's voice unless the user has the necessary rights and permission. Do not present converted speech as an authentic recording of someone who did not produce it.
- No voice samples or converted recordings are saved by default. Any later save/export function needs a separate user action and its own product-level review.
- Model author, source, licence and user-provided consent acknowledgement remain visible in local model details.
- Brightdesk logos, names, UI, icons and application identity remain Brightdesk-owned. Do not import the candidate desktop application or branding.

## Delivery sequence and merge gates

### Gate 1 — source and build admission

- Pin the exact upstream commit and retain its MIT licence and attribution for every imported source file.
- Select the smallest dependency closure that can perform local CPU conversion.
- Disable every network model-import/default feature and every unrelated GUI, plugin and GPU backend.
- Complete a component-by-component dependency, native-code, licence, security and model-format audit.
- Decide how oneDNN is provisioned, hashed, packaged and verified offline on all three desktop platforms.
- Generate Cargo.lock only with the pinned Rust toolchain; never hand-edit it.

### Gate 2 — Brightdesk conversion contract and native adapter

- Add a separate conversion service and typed errors; leave ASR and dictation unchanged.
- Add bounded input/output buffers and an explicit duplex-device lifecycle.
- Add local model selection/admission and fail-closed handling for invalid, unlicensed or unavailable assets.
- Add tests with synthetic PCM only: limits, malformed frames, non-finite samples, output validation, queue overflow, cancellation, device loss, session ownership, shutdown and proof that the conversion path does not access the network.
- Test a deterministic test provider separately from the actual RVC provider. A fake or passthrough provider is not evidence that voice conversion works.

### Gate 3 — real local conversion verification

- Build and run the actual CPU inference backend with a separately licensed local test model.
- Verify real input-to-converted-output behavior, audio quality, latency, CPU and memory use, clipping, drift and sustained-session stability.
- Verify microphone permission, device changes, output routing, stop/cancel and clean shutdown on Windows, macOS and Linux.
- Retain exact commit, lockfile, dependency audit and exact-head CI evidence. Do not advertise a platform until its acceptance is complete.

### Gate 4 — ten-product integration

Integrate the stable, immutable Brightdesk Voice package into each of the ten applications through its trusted main/preload boundary. Each app owns its own UI, settings and device preferences; shared engine code and locally installed model files are reused. Verify every app's packaged native-host path, bridge trust checks, start/stop/cancel, visible state, keyboard access, screen-reader labels and application shutdown.

No product should expose a working conversion control until the real native engine, model admission, platform checks and that product's end-to-end path pass. The Suite launcher and customer-facing product names remain unchanged.

## Current blockers and truthful status

- The archived Storytold implementation is not reusable under the reviewed licence evidence.
- The MIT-licensed candidate has been source-reviewed, but no candidate runtime source has been imported into Brightdesk.
- The oneDNN SDK requirement is an unresolved native build and packaging gate.
- The shared dictation native host remains a separate foundation and its recognizer Start path still returns `model-unavailable` until a reviewed ASR provider/model is admitted. This must not be confused with audio-to-audio conversion.
- Draft PR #68 now contains a separate opt-in `rvc-cpu` provider path, a content-derived local model catalogue/import flow, a trusted approval store, duplex capture/render session handling and dedicated conversion IPC. These are implementation claims from source review only: the exact-head feature build, model-backed inference, installed-package launch and physical microphone/speaker operation are still awaiting passing evidence.
- The local editing environment does not contain the repository-pinned Node.js/Rust toolchains; however, the exact bridge commit passed the GitHub-hosted Node/Rust validation recorded above. No actual RVC runtime, microphone capture, output rendering, or model inference was built or tested.

This document establishes the separate implementation route and the admission gates. It is not a claim that Brightdesk voice conversion is complete or ready for customer use.

## Installer staging contract

Product Electron Builder configurations must call `require('@brightdesk/voice/prepare-native-host').prepareNativeHost({ destinationDirectory: path.resolve('release/voice-runtime') })` during `beforePack`, then include `{ from: 'release/voice-runtime', to: 'native-host', filter: ['**/*'] }` in `extraResources`. At runtime the trusted manager resolves `resources/native-host/brightdesk-voice-native-host[.exe]`; the matching oneDNN shared library must remain in that same directory. The helper builds oneDNN from the pinned source if no SDK override is supplied, and builds universal x64/arm64 on macOS. Windows packaging requires the Visual Studio C++ toolchain; all platforms require Git, CMake and a Rust toolchain. The installer build must run on the actual target platform. This staging path has been implemented in the shared helper but still requires per-platform package verification before release.
## Current implementation state — 20 December 2026

The branch now includes a native conversion session in `native-host/src/rvc_conversion.rs`, an explicit model-library API and consent store, a sandboxed local conversion manager, and the `scripts/prepare-native-host.cjs` packaging helper. The ten standalone application repositories have separate draft PRs that call this shared manager; the application Electron Builder configs invoke the helper in `beforePack` and stage `release/voice-runtime` to `resources/native-host`. The Suite launcher is outside this change. The helper pins the oneDNN source commit, builds a THREADPOOL/GPU NONE SDK, compiles the native host, copies the matching dynamic library and Apache-2.0/third-party notices, and writes a SHA-256 manifest.

This is an implementation on a draft branch, not a release. The exact-head GitHub workflow must pass the feature build, tests, Clippy, runtime staging and artifact upload. Windows, macOS universal, Linux package builds and real microphone/speaker operation still require their own validation. The default native-host build remains disabled for conversion; only the opt-in RVC feature activates the engine. Model files are user-supplied, metadata claims are not verified, and each model is admitted only after local confirmation of licence rights and source-voice permission.
