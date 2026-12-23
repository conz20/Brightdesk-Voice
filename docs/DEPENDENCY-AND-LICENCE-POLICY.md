# Dependency and licence policy

**Status:** runtime dependencies and native components are permitted and expected where needed to deliver working local dictation. Brightdesk-Voice is not required to remain dependency-free.

## Admission rules

Every direct and transitive dependency must be pinned and recorded before it is relied on for a release. Record the exact package/version or immutable source, maintainer/release activity, licence text, transitive licences, security advisories, platform footprint, native build requirements, network/download behavior, and notices or redistribution obligations.

A package README badge or repository-level licence label is not enough. Review the exact resolved Cargo.lock and the actual native archives that are built or bundled.

## Prototype dependency direction

| Dependency | Role | Current prototype direction |
|---|---|---|
| CPAL 0.18.2 | Cross-platform microphone/device I/O | Approved for engineering implementation; exact resolved tree and platform verification required |
| Sherpa-ONNX 2.0.4 | Local ASR runtime and Rust API candidate | Exact tag/API/build-script review recorded; not admitted. Wrapper/sys declare Apache-2.0. Native licences, resolved dependencies, security, verified archives, offline build and packaging remain required; see the [2.0.4 audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md). |
| Brightdesk bounded audio buffer | Bounded transfer between audio callback and worker | Internal implementation under review; tests have not yet executed |
| `vocal-fast-rs 0.4.1` | Optional local RVC audio-to-audio conversion runtime | Exact Git commit `5ffc3637f27af1cf74f57394a81a1096106adc48`; upstream workspace declares MIT | Draft engineering integration in PR #68; model-import/default network feature disabled; actual feature build and full dependency review remain open |
| oneDNN 3.14.2 | Native CPU inference operators for RVC | Exact source commit `4db284662a37cf46401655b5ee99391d9de52c00`; Apache-2.0; must use THREADPOOL runtime | Draft CI builds an offline SDK from pinned source; no release packaging approval. Generic OpenMP distro package was proven incompatible |

The Sherpa-ONNX 2.0.4 Rust wrapper defaults to static linking; shared linking is an explicit alternative. Its sys build script can download a version-matched native archive through `ureq` when a usable local input is not present. This is build-time acquisition, not runtime inference or audio upload, but Brightdesk must block that fallback. Use a fresh isolated Cargo target directory, a pre-provisioned archive supplied through `SHERPA_ONNX_ARCHIVE_DIR` or `SHERPA_ONNX_LIB_DIR`, independent SHA-256 verification, and network-blocked compilation. `CARGO_NET_OFFLINE=true` alone does not stop the custom build-script download. The build process does not itself establish archive provenance or licence compliance. See the [2.0.4 candidate audit](SHERPA-ONNX-2.0.4-CANDIDATE-AUDIT.md).

CPAL's native backends and development requirements must be recorded per target OS. Do not enable optional backends such as ASIO, JACK, PipeWire, or PulseAudio unless a measured product requirement needs them and the relevant SDK/system-library obligations are documented.

## Runtime restrictions

- No cloud inference or third-party voice APIs.
- No network connection in the audio capture or recognition loop.
- No telemetry, analytics, crash reporting, advertising, or customer-audio upload.
- No paid runtime services, subscriptions, customer accounts, activation, or licence servers.
- No automatic third-party model/executable/library downloads during ordinary dictation.
- Build-time package acquisition is allowed when versions, sources, artifacts, integrity hashes, and licences are recorded and reproducible.
- Model and language resources must be delivered through the Brightdesk-controlled resource process or an approved offline package.
- No dependency may force an unapproved downgrade of Brightdesk's toolchain.
- No unreviewed binary blobs, SDK downloads, or opaque build side effects.

## Models and datasets

Source code, model runtime libraries, model configuration, pretrained weights, and training datasets are distinct review items. A permissive runtime-library licence does not prove that model weights or training data can be used or redistributed.

Every model needs:
1. Exact model name, version, immutable source revision, and SHA-256 for every file.
2. Model-weight licence and evidence of authority to grant that licence.
3. Training-data provenance and applicable use restrictions.
4. Redistribution, attribution, notice, and commercial-use terms.
5. Supported languages, sample rate, model size, and hardware requirements.
6. Security review and a documented offline-delivery decision.

Do not bundle or offer a model resource until the rights and complete artefact set have been verified. A model card alone is not enough when the source checkpoint or training lineage has different or missing licence information.

## Candidate register

See [MODEL-AND-DEPENDENCY-PROVENANCE.md](MODEL-AND-DEPENDENCY-PROVENANCE.md) for exact evidence and decisions. CPAL 0.18.2 is the current audio-I/O implementation candidate in draft PR #55; physical-device acceptance and full native dependency review remain open. Sherpa-ONNX 2.0.4 is the current ASR runtime candidate, not an admitted dependency. Moonshine Tiny English is an English utterance-model candidate only. No speech model is approved for redistribution yet.

## Toolchain

Recheck the live Brightdesk toolchain contract before changing manifests or build jobs. The currently pinned Voice baseline is Node.js 26.14.0 LTS and Rust 1.100.1 stable (verified 2 December 2026 against the official release records). Keep package.json, rust-toolchain.toml, workflow setup actions, tests and engineering documentation aligned to those exact versions. Recheck official stable releases before each toolchain change. The Voice workspace must not downgrade the toolchain to satisfy a research dependency. Electron is not required by this engine repository.

## Licence decision

The repository owner approved the **MIT License** for original Brightdesk-authored
material on 18 December 2026. Cargo workspace packages and the private Node
catalogue-tools package declare `MIT` metadata. The standard terms are in the
root [LICENSE](../LICENSE); the covered Brightdesk materials and exclusions
are defined in [LICENSE-SCOPE.md](../LICENSE-SCOPE.md). Third-party data and
runtime/model candidates retain their separate terms in
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

This grant does not cover third-party source, datasets, pretrained model
weights, native libraries, assets, or other material with separate notices.
Those items retain their own terms and must pass their own provenance,
security, attribution and redistribution review. A runtime-library licence
does not clear model weights or training data.

The archived Storytold realtime-voice-conversion project remains reference-only:
no code, models, assets or dependencies from it are included, and the
Brightdesk MIT licence does not extend to that upstream repository.

Third-party dependencies may be used under their own licences, with complete
source/attribution notices and compliance with their redistribution conditions.


## Provider-neutral recognition contract

The internal `brightdesk-voice-core` crate defines the provider-neutral local recognition API and has no third-party Rust dependency. It does not capture audio or load speech models. Its 31 core unit tests and seven feature-gated no-op integration tests are written but remain unverified until the pinned Rust workflow executes. The contract and its exact scope are documented in [RECOGNITION-CONTRACT.md](RECOGNITION-CONTRACT.md).

## Voice-conversion dependency gate

Draft PR #68 pins the MIT-licensed `vocal-fast-rs` v0.4.1 runtime and oneDNN 3.14.2 at their exact source commits. The upstream runtime's default `model-import` feature is not enabled; model selection must use locally provisioned assets only. The CPU backend requires a standalone oneDNN THREADPOOL SDK, not a generic OpenMP package. CI must build the SDK from the pinned oneDNN source, verify its commit, and compile/test/clippy/build the optional feature. Keep this dependency opt-in until that evidence exists.

The source code licence is not a model licence. Each RVC package, HuBERT/RMVPE component, FAISS index, source/reference voice, and training dataset needs its own exact provenance, permission, use and redistribution review. No RVC model weights are included or approved by PR #68.
