# Model and dependency provenance register

This register separates code/runtime dependencies from speech models and datasets. A library licence does not establish rights to a model's weights or training data.

## Runtime and audio dependencies

| Item | Role | Source / exact version | Licence evidence | Decision and outstanding work |
|---|---|---|---|---|
| CPAL | Cross-platform audio capture and device access | https://github.com/RustAudio/cpal/tree/v0.18.2; release commit e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7 | Upstream release and tagged manifest; Apache-2.0 | Approved for engineering implementation. Resolve and lock every target-specific dependency; verify Windows, macOS, and Linux capture/device lifecycle; produce notices. |
| Sherpa-ONNX Rust API | On-device streaming/offline ASR | https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.1 | Cargo manifests declare Apache-2.0 for sherpa-onnx and sherpa-onnx-sys | Approved for engineering implementation. Lock all Rust dependencies; verify build scripts, platform archives, checksums, native linking, notices, and security findings. |
| Sherpa-ONNX native runtime archives | Native ASR runtime libraries | Version-matched v2.0.1 assets from https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1 | Release asset checksums and source licence must be retained with the selected archive | Build-time inputs only. Select the exact archive for each supported OS/architecture, verify its SHA-256 against the official release checksum list, and store a reproducible offline copy. |
| Brightdesk bounded audio buffer | Bounded handoff between capture and worker threads | Internal Brightdesk-Voice feature branch feature/bounded-audio-buffer | Internal source; repository licence decision remains open | Under review. 18 tests are written but have not been compiled or run successfully. Do not call it verified or real-time safe. |

### CPAL 0.18.2 evidence

- Upstream release page identifies 0.18.2 as the latest listed release, dated 16 August 2026.
- The default native backends include WASAPI on Windows, CoreAudio on macOS, and ALSA on Linux.
- Keep optional backends disabled until a documented requirement exists.
- Linux builds require the relevant ALSA development files.
- Upstream release notes: https://github.com/RustAudio/cpal/releases/tag/v0.18.2
- Exact manifest: https://github.com/RustAudio/cpal/blob/v0.18.2/Cargo.toml

### Sherpa-ONNX 2.0.1 evidence

- Upstream release v2.0.1 was published on 26 October 2026.
- The Rust wrapper and sys crate declare Apache-2.0.
- The Rust wrapper provides online/streaming and offline recognition APIs.
- The default static build downloads an OS/architecture-matched native archive from the versioned upstream GitHub release. SHERPA_ONNX_LIB_DIR and SHERPA_ONNX_ARCHIVE_DIR are provided for pre-provisioned libraries/archives.
- Build script: https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.1/sherpa-onnx/rust/sherpa-onnx-sys/build.rs
- Rust crate manifest: https://github.com/k2-fsa/sherpa-onnx/blob/v2.0.1/sherpa-onnx/rust/sherpa-onnx/Cargo.toml
- Rust API examples: https://github.com/k2-fsa/sherpa-onnx/tree/v2.0.1/rust-api-examples
- Release and checksum list: https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.1

The complete resolved dependency set and every native release asset still need to be added to the repository's generated provenance evidence before customer release.

## Speech model candidates

| Candidate | Role | Licence / provenance evidence | Decision |
|---|---|---|---|
| Official OpenAI Whisper `tiny.en` checkpoint | Initial English offline-dictation baseline | The official OpenAI Whisper README explicitly states that code and model weights are released under MIT: https://github.com/openai/whisper. The official loader pins the `tiny.en` checkpoint URL containing SHA-256 `d3dd57d32accea0b295c96e26691aa14d8822fac7d9d27d5dc00b4ca2826dd03`: https://github.com/openai/whisper/blob/main/whisper/__init__.py | Approved as the initial prototype model source. Generate the ONNX files from this exact official checkpoint using the pinned Sherpa-ONNX v2.0.1 export script; record exporter inputs, Python build dependencies, output hashes, and MIT/Apache notices. Do not use an unverified mirror as the provenance root. This model is utterance-based, not token-streaming. Measure Australian-English accuracy and latency before selecting it for release. |

| Candidate | Role | Licence / provenance evidence | Decision |
|---|---|---|---|
| sherpa-onnx streaming Zipformer English (2023-06-26 export) | Low-latency English streaming ASR prototype | The exported Hugging Face mirror declares Apache-2.0: https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-en-2023-06-26. It identifies the upstream training checkpoint as https://huggingface.co/Zengwei/icefall-asr-librispeech-streaming-zipformer-2023-05-17. An open upstream issue reports that the original checkpoint repository has no declared licence and questions whether the exported mirror can establish redistribution rights: https://github.com/k2-fsa/icefall/issues/2102 | Do not bundle or redistribute pending confirmation of the model owner's rights and training-data terms. |
| Other Sherpa-ONNX ASR models | Alternative streaming or offline recognizers | Each model has its own weights, source, training-data, and use terms | Evaluate separately; no blanket approval from the Sherpa-ONNX runtime licence. |

## Excluded reference material

The archived Storytold realtime-voice-conversion project may be consulted only for high-level lessons. Its repository does not establish source reuse rights. Do not copy or fork its code, assets, models, or documentation.

## Required record for each model or package

1. Exact name, version, immutable commit or artifact identifier.
2. Canonical source and retrieval date.
3. SHA-256 hash for each source archive, binary, or model file.
4. Exact licence text, copyright notices, attribution, and redistribution obligations.
5. Model-weight licence, training-data provenance, and use restrictions, where applicable.
6. Full resolved dependency tree and notices.
7. Security review and known vulnerabilities.
8. Platform, architecture, accelerator, and toolchain compatibility.
9. Network behavior and reproducible offline build/execution evidence.
10. Artifact size, storage implications, and approved delivery channel.
11. Reviewer, decision date, conditions, and rejection rationale if applicable.

A model-card label or runtime-library licence is not a substitute for the exact upstream rights evidence. A benchmark result is meaningful only with hardware, configuration, input conditions, and measurement method.
