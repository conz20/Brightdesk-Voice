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
