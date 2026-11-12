# Brightdesk-Voice

**Role:** shared voice and dictation engine for the Brightdesk ecosystem  
**Status:** active engineering; local dictation implementation in progress  
**Release status:** not yet approved for customer release  
**Product status:** shared infrastructure, not an eleventh Brightdesk product

Brightdesk-Voice is the shared speech foundation for the ten approved Brightdesk products. Its first customer-facing capability is **local speech-to-text dictation**: capture speech from a microphone, transcribe it on the device, and return text to the product the person is using.

The owner has authorised the work needed to make dictation functional, including the required Rust crates, native libraries, runtime components, model-resource work, documentation, and updates to the main branch. The project must not be kept artificially dependency-free.

## Brightdesk ecosystem

Brightdesk-Voice is shared engineering infrastructure. It is intended to provide one maintained dictation engine to:

1. Pages
2. Sheets
3. Decks
4. Notes
5. Database
6. Forms
7. Lists
8. Planner
9. To Do
10. Workspace

These remain the only ten customer products. Voice is not a separate customer product or product tile. Each product will integrate the shared engine through a documented adapter and its own user interface.

## Dictation goals

- Microphone and input-device discovery on Windows, macOS, and Linux.
- Explicit start, stop, cancel, permission-denied, and device-loss handling.
- Bounded audio capture with safe callback behavior.
- Audio format conversion and resampling where required by the recognizer.
- Local speech recognition across a growing range of the world's spoken languages, including partial and final transcription results.
- Language and locale selection, confidence-aware language detection, dialect variants, and code-switching where the selected model supports them.
- Native-script output, right-to-left text, diacritics, and locale-specific punctuation and formatting.
- A clear path for punctuation, language resources, and Brightdesk dictionary support.
- An active coverage programme for lower-resource, indigenous, and regional languages; English must never be the only model or permanent priority.
- Text returned to the active product without silently sending it elsewhere.
- Offline recognition after the required runtime and approved language resources are installed.

Platform support is a target, not a claim of completion. Each operating system remains unverified until its build, microphone permissions, capture, recognition, shutdown, and packaging checks have passed.

## Privacy and operating boundaries

- Speech recognition runs locally. No cloud inference or third-party speech API is part of the dictation path.
- Microphone capture is user-initiated, visibly indicated, and stoppable at any time.
- Audio is transient and held in bounded memory by default. No background recording or automatic audio persistence.
- Audio, transcripts, voice samples, embeddings, and document content must not be uploaded to Brightdesk-AI or another remote service.
- No telemetry, analytics, advertising, crash reporting, customer accounts, subscriptions, or paid runtime services.
- Logs may contain necessary operational errors and timing/device metadata only; never captured audio or dictated text.
- Model and language resources are separate from code dependencies. They require their own provenance, licence, integrity, size, and redistribution checks and must use the Brightdesk-controlled resource process.
- Build-time package acquisition must be pinned, recorded, and reproducible. Runtime dictation must not fetch arbitrary executables, libraries, or models from third-party hosts.

## Dependencies and native components

Use the packages and platform libraries needed to deliver reliable dictation. Direct and transitive dependencies are permitted when they are pinned, documented, licence-checked, security-reviewed, and tested. Native SDKs and operating-system libraries may be included or provisioned when required.

Current engineering evaluation:

- **CPAL 0.18.2** — cross-platform audio device access and microphone capture.
- **Sherpa-ONNX 2.0.1** — local speech-recognition runtime with a Rust API. The first English model candidate is the official OpenAI Whisper `tiny.en` checkpoint, exported to ONNX through the pinned Sherpa tooling for utterance-level offline recognition.

These are the selected prototype integration direction, not a claim that the full application has been built or verified. The official Whisper `tiny.en` checkpoint is an English-only baseline, not the multilingual solution. Multilingual Whisper and Qwen3-ASR are being evaluated for wider language coverage. Whisper's model card reports 98 training languages while its tokenizer contains 100 language codes; Qwen3-ASR 0.6B and 1.7B claim 30 languages plus 22 Chinese dialect/variety labels. These are research claims, not verified Brightdesk support. Mozilla Common Voice provides additional evaluation material across 295 scripted-speech locales and 80 spontaneous-speech locales; dataset presence is not model support. Every model, dataset, and weight file still requires separate provenance, rights, quality, and offline-delivery checks. See [Multilingual language coverage](docs/LANGUAGE-COVERAGE.md) and the [speech corpus inventory](data/speech-corpus-inventory.json).

## Repository documentation

- [Architecture](ARCHITECTURE.md)
- [Threat model](docs/THREAT-MODEL.md)
- [Dependency and licence policy](docs/DEPENDENCY-AND-LICENCE-POLICY.md)
- [Model and dependency provenance register](docs/MODEL-AND-DEPENDENCY-PROVENANCE.md)
- [Multilingual language coverage](docs/LANGUAGE-COVERAGE.md)
- [Machine-readable language/model coverage](data/language-coverage.json)
- [Speech corpus inventory — Common Voice v27.0 and v5.0](data/speech-corpus-inventory.json)
- [Global Glottolog 5.4 languoid inventory](data/glottolog-languoid-inventory.json)
- [Global languoid inventory schema](schemas/glottolog-languoid-inventory.schema.json)
- [Coverage catalogue schema](schemas/language-coverage.schema.json)
- [Roadmap](docs/ROADMAP.md)
- [Benchmarking method](docs/BENCHMARKING.md)
- [Architecture decision record — provider-neutral audio pipeline](docs/DECISIONS/0001-provider-neutral-audio-pipeline.md)
- [Architecture decision record — multilingual language catalogue and model adapters](docs/DECISIONS/0002-multilingual-language-catalogue-and-model-adapters.md)
- [Contribution guide](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Repository licence decision](docs/LICENCE-DECISION.md)

## Language catalogue validation

The machine-readable catalogue is checked by a dependency-free Node.js validator and regression tests. Use the exact Brightdesk Node.js version, 24.22.2:

```bash
npm run validate:languages
npm test
```

The in-progress registry contains 363 distinct BCP 47 entries: 101 with model language-code claims and 262 still awaiting model evaluation. It includes 340 locale identifiers from two Common Voice evaluation releases (295 scripted and 80 spontaneous; 35 occur in both). It is not a complete world-language inventory and none of the model claims are verified Brightdesk support. The validator checks schema constraints, BCP 47 tag identity, duplicate identifiers, model references, language/variant/token counts, licence restrictions, and verification evidence. It preserves specific IANA subtags instead of collapsing languages into their broader macrolanguages. Whisper's 98 model-card training languages are kept separate from its 100 tokenizer language codes. Regression tests also check corpus locale links and reproduce per-locale aggregate totals. Verification requires at least two native/fluent reviewers, a lawful evaluation corpus, measured quality metrics and thresholds, platform results, and an independently reviewed model licence. CI runs these checks on pull requests that touch the catalogue or its tooling.


## Global language and variety discovery

The separate [Glottolog 5.4 languoid inventory](data/glottolog-languoid-inventory.json) contains **27,275 source records** across 13,773 dialect-level, 8,623 language-level and 4,879 family-level entries. Its source categories include 7,685 records classified as **Spoken L1 Language** and 228 as **Sign Language**. These are Glottolog taxonomy records, not a count of currently living languages or a claim of Brightdesk recognition support. The full inventory also preserves other Glottolog categories such as pidgins, mixed languages, speech registers, unattested entries and unclassifiable records.

The source release, CC BY 4.0 attribution, transformation and limitations are documented in [Multilingual language coverage](docs/LANGUAGE-COVERAGE.md). The data uses Glottocodes, not BCP 47 tags; it keeps dialect, family, spoken and signed classifications distinct and does not invent missing language identifiers. Sign languages are a separate visual-language research area, not microphone dictation.

A developer may refresh this pinned metadata snapshot only with the explicit command \`npm run import:glottolog -- --refresh-glottolog-v5.4\`. The importer verifies both source Git blob hashes, prepares the complete replacement in a staging directory, and preserves the previous snapshot if publishing fails. This is never run by a customer product at install or runtime and does not download speech models, audio or transcripts.

## Dictation implementation tracking

The owner-approved implementation work is tracked in [issue #5 — shared local dictation runtime](https://github.com/conz20/Brightdesk-Voice/issues/5). This includes microphone capture, local ASR, model/resource rights, bounded streaming, and integration into the ten existing products.

## Current implementation and verification

The bounded audio-buffer prototype is on the [feature branch](https://github.com/conz20/Brightdesk-Voice/tree/feature/bounded-audio-buffer), with its work tracked in [draft PR #4](https://github.com/conz20/Brightdesk-Voice/pull/4). The branch contains 18 written Rust unit tests for capacity limits, FIFO ordering, wraparound, overflow, contention, poisoned locks, and reference-queue comparisons.

Those 18 tests have **not** been compiled or executed successfully. The buffer is a storage primitive; it is not yet microphone capture or speech recognition. Do not describe the current runtime as working until the relevant checks and platform tests pass.

GitHub Actions is still failing before runner allocation, with runner ID 0 and zero executed steps. The investigation is tracked in [issue #3](https://github.com/conz20/Brightdesk-Voice/issues/3). This is an infrastructure blocker, not a passing test result or a confirmed Rust source failure.

## CI resource policy

The repository foundation and language-catalogue checks use Brightdesk's private self-hosted macOS ARM64 runner with Node.js `24.22.2`. They do not use GitHub-hosted paid runners. The workflow grants `contents: read` only and pins its third-party Actions by immutable commit SHA.

## Engineering sequence

1. Verify and retain the bounded audio-buffer foundation.
2. Implement device enumeration and bounded microphone capture.
3. Add local speech recognition and a controlled model-resource layout.
4. Build the multilingual language/locale layer, then add transcription lifecycle, partial/final results, punctuation, dictionaries, and offline language-resource support.
5. Integrate the shared engine with the ten Brightdesk products.
6. Verify privacy, performance, dependency notices, installers, and behavior on Windows, macOS, and Linux.

No customer release or cross-platform support claim is made until its evidence is available.
