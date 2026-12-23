# Realtime voice-conversion reference review

**Reference:** https://github.com/storytold/realtime-voice-conversion  
**Reviewed:** 18 December 2026  
**Decision:** retain as an engineering reference only; do not copy or add its implementation as a Brightdesk dependency.

## What the reference project does

The archived project is a voice-conversion prototype, not a speech-to-text dictation engine. Its Rust sidecar captures and plays audio, sends microphone audio through Protocol Buffers/ZeroMQ to a Python sidecar, and uses a CycleGAN-VC pipeline to convert the incoming voice into target speech.

The upstream README reports approximately 4.39 seconds of initial delay in its described setup, increasing to around 6 seconds later, with drift accumulating over time. Those figures are the upstream author's historical report, not a benchmark of Brightdesk or a current performance guarantee.

## Reuse decision

The repository page identifies the project as archived on 10 October 2026. The reviewed root contains no licence file or licence declaration, so permission to copy, adapt, or redistribute its source code has not been established. Do not copy its Rust/Python files, CycleGAN code, model assets, or dependency set into Brightdesk-Voice unless the rights holder supplies a suitable licence and the exact material receives a separate legal and technical review.

The project also relies on an obsolete stack for Brightdesk's current direction: CPAL 0.10.0, older Prost/ZeroMQ dependencies, a Python model sidecar, and a machine-specific absolute path dependency (`/home/bt/dev/world-sys`). These are not suitable to import into the current Rust workspace.

## Brightdesk licensing boundary

Brightdesk-Voice now has an MIT licence for original Brightdesk-authored work;
see the repository root [LICENSE](../LICENSE) and [licence scope](../LICENSE-SCOPE.md). That licence does **not** apply
to or relicense any material from this reference project. The upstream
repository remains archived and no licence declaration was found in the
reviewed root. No upstream source, models, assets, data, protocol files or
dependencies have been imported. Any future reuse still requires permission
for the exact upstream material.

## Useful engineering observations for Brightdesk

These are general design observations, not copied implementation:

1. **Keep audio I/O separate from model work.** Microphone/device callbacks should hand off bounded audio to worker processing; inference must not run inside the callback.
2. **Treat streaming as a lifecycle, not just a pipe.** Start, stop, cancellation, device loss, worker shutdown, buffer drain/discard, and error propagation all need explicit behavior.
3. **Measure latency and drift over sustained sessions.** Record timing and buffer-health metadata without recording audio or transcript content. Test short and long sessions, not only a successful startup.
4. **Keep the transport and recognizer replaceable.** A model or worker implementation should sit behind Brightdesk's provider-neutral local-recognition contract rather than dictate the public API.
5. **Use bounded buffering and back-pressure.** Do not import unbounded queues or blocking callback behavior from a prototype.

Brightdesk-Voice already has the relevant foundations: bounded PCM storage, an SPSC hand-off ring, streaming resampling, a worker outside the capture callback, coordinated capture/recognition lifecycle contracts, and provider-neutral recognizer interfaces. The reference therefore does not justify duplicating those components or adding ZeroMQ/Python/CycleGAN to the product.

## Explicit scope boundary

Brightdesk-Voice's approved customer capability remains **local speech-to-text dictation** for the ten Brightdesk products. Real-time voice conversion (changing one speaker's voice into another voice) is a different feature with different model, consent, identity, privacy, safety, licensing, and performance requirements. This reference review does not authorise voice conversion, voice cloning, remote processing, persistent recordings, or a new customer-facing product.

## Admission checklist if reconsidered

Before any implementation is considered, require all of the following:

- Written licence and provenance for every source file, model, dataset, and derived artifact.
- A current, maintained upstream revision and reproducible dependency/native-build review.
- A documented Brightdesk use case that fits the local-first product charter.
- Explicit user consent and safeguards appropriate to any voice transformation.
- Bounded-memory streaming design, cancellation, device-loss handling, and measured long-session latency/drift.
- Offline operation and Windows, macOS, and Linux acceptance evidence.
- No telemetry, cloud inference, third-party runtime downloads, or audio-content logging.

Until those gates are met, keep this project as a research pointer only.


## Follow-up: licensed implementation candidate reviewed

**Candidate:** [MosRat/vocal-fast-rs](https://github.com/MosRat/vocal-fast-rs)  
**Reviewed revision:** `5ffc3637f27af1cf74f57394a81a1096106adc48` (`v0.4.1))  
**Code licence:** MIT  
**Review date:** 19 December 2026  
**Decision:** technically promising for a separate, local-only integration spike; not yet adopted.

This is not the archived Storytold project and must not be represented as the same source. It has a portable Rust CPU graph backend, a CPAL audio backend, a model format/importer, streaming audio boundaries and a backend-neutral inference engine. Its normal workspace checks are designed to run without GPU SDKs on Linux, macOS and Windows. The repository's Tauri desktop application is Windows-oriented; Brightdesk would use only the Rust runtime pieces and its own Electron UI.

### Brightdesk admission restrictions

- Use only the MIT-licensed source code at the exact reviewed revision and preserve its MIT licence and attribution.
- Do not import the Tauri app, Voicemeeter routing, OBS plugins, DirectML, TensorRT, CUDA, GPU SDK setup or upstream branding.
- Build only the portable CPU backend initially. Do not assume performance or real-time quality until measured on Brightdesk's minimum supported desktop hardware.
- Disable the upstream `model-import` feature: it is enabled by default in that project and includes `reqwest`/network model retrieval. Brightdesk must not fetch voice models from third-party services.
- Accept model files only from a user-selected local path. Keep model provenance and licence metadata with the local model record; require users to confirm they have rights to use the selected voice model and any reference voice.
- Do not bundle or redistribute voice weights from its external model collection. The upstream code MIT licence does not license external model weights.
- Keep microphone permission explicit, show a clear conversion-active indicator, provide immediate stop/cancel, and never persist or transmit microphone audio by default.
- Do not claim macOS/Linux support until native audio capture, model load, conversion, output and long-session drift tests pass on those platforms.

### Why it is not copied into Brightdesk yet

The candidate is much closer to the requested feature than the archived Storytold prototype, but it is a multi-crate inference system rather than a small drop-in library. A correct adoption requires importing and pinning its dependency graph, producing a new Cargo.lock, reviewing every transitive licence, adding a Brightdesk-owned adapter and model admission flow, and running real audio and model tests. This environment can inspect and write repository files but cannot run Cargo locally or dispatch the Voice repository's manual, compute-gated CI workflow. Pushing an unbuilt native inference dependency straight to `main` would not meet Brightdesk's verification rules.

**Next implementation gate:** create a focused CPU-only integration branch in Brightdesk-Voice, with all model-network features disabled, and have the full dependency-locked Rust workflow pass before merging. The original unlicensed Storytold source remains reference-only.


## Follow-up technical audit: keep RVC conversion separate from ASR dictation

The source audit confirms that the candidate is an **RVC voice-conversion engine**, not a speech recogniser. Brightdesk-Voice's current `brightdesk-voice-core` API is explicitly an ASR contract (`LocalRecognizer`, `RecognitionRequest`, transcript segments); it does not expose the source/target voice-conversion controls or an audio-to-audio conversion contract. The two systems must not be wired together by pretending an RVC model implements `LocalRecognizer`.

The candidate has a plausible portable CPU path:
- `vocal-engine/cpu-graph` enables the CPU graph backend.
- `vocal-runtime/audio-host` enables local audio device capture.
- `vocal-runtime/model-import` is a separate feature and is **enabled by default** upstream. Its implementation includes HTTP clients and remote model providers. Brightdesk must depend on the runtime with `default-features = false`, and explicitly enable only the reviewed local CPU/audio features if it adopts the crate.
- The candidate's model collection is external. Its MIT source-code licence does not establish the licence or redistribution rights for RVC checkpoints, HuBERT, RMVPE, retrieval indexes, or bundled voice assets.

### Safe integration boundary

A Brightdesk adapter must be a separate conversion service with a clear contract: user-selected local model path; explicit input/output device; source and target sample-rate/channel validation; bounded audio buffers; start/stop/cancel; model-load status; finite-output validation; latency/error reporting; and no persistence or network calls by default. It must not reuse the ASR transcript interface.

### Gate before any source import

The current repository exposes a manual CI workflow that requires an explicit confirmation that included GitHub Actions compute is available and must not run on paid overage. This review session has no workflow-dispatch capability and cannot run Cargo locally. Therefore I have not copied an unbuilt multi-crate runtime into `main`. The next safe implementation step is a separately reviewed, CPU-only branch that:
1. vendors only the minimum required crates at the exact reviewed commit;
2. disables `model-import`, all remote providers, DirectML, TensorRT, Tauri, OBS and CLI features;
3. includes no external model weights;
4. records every transitive dependency and licence;
5. adds Brightdesk-owned local model admission, conversion controls and bounded audio adapter tests;
6. passes the existing dependency-locked Rust workflow before merge; and
7. is qualified on Windows, macOS and Linux before the feature is advertised.

**Status remains:** source candidate reviewed; no RVC conversion runtime is yet integrated or shipped in Brightdesk. This is a deliberate safety boundary, not a completed feature.
