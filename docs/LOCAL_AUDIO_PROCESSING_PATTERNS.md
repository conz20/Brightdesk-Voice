# Local audio-processing source review

**Reviewed source:** `storytold/artcraft`, tag `artcraft-v0.41.1`, commit `07ebde1454d4bc99f0d9add90618fb4d871f6b1d`.

## Brightdesk Voice boundary

Brightdesk-Voice owns local microphone capture contracts, bounded PCM buffers, resampling, recognition-session lifecycle and the provider-neutral local speech-recognition interface. A working microphone-to-transcript feature requires a real local recognition adapter, approved model weights and acceptance tests on all supported desktop platforms.

## Upstream audio assessment

The selected ArtCraft source contains audio playback coordination and sound/media handling in the creative editor. A framework-neutral playback-coordination adaptation is already present in Brightdesk-Common-Libs with its own source attribution. That utility coordinates local playback; it is not microphone capture, speech recognition, transcription or audio model execution.

No ArtCraft audio model, generated sound, sound effect, speech-recognition service, microphone service or remote audio API was copied into Brightdesk-Voice. The ArtCraft NOTICE identifies some bundled third-party sounds as excluded from the repository's general MIT/Apache code grant.

## Safe local-audio rules

- Keep microphone capture and speech recognition on-device.
- Bound audio buffers, sample rates, channel counts, frame sizes and worker concurrency.
- Keep capture callbacks limited to bounded hand-off work; perform heavier resampling and recognition outside real-time callback paths.
- Support explicit start, stop, cancellation, permission failure and device-loss states.
- Do not upload recordings, transcripts or customer text to an external service.
- Do not add a provider endpoint, API key, cloud transcription account or third-party audio asset.
- Keep the product-facing microphone indicator and transcript insertion target in the product; Voice owns the shared native/audio contract.

## Status

This review adds no microphone adapter, model weights, third-party sound or remote recognition integration. Existing Voice implementation and acceptance status remain unchanged. The already-existing Common-Libs playback utility is separate from the Voice capture/recognition pipeline.