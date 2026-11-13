# Model-pack manifest and local integrity checks

**Status:** metadata contract and validator prototype. No model weights are included or approved by this document.

## Purpose

A model pack is an optional, versioned set of local speech-recognition resources plus a manifest. The manifest records the exact runtime, recognition mode, expected audio format, language claims, provenance, licence review, file inventory, sizes, and SHA-256 digests.

The example at data/model-pack.example.json is deliberately metadata-only. It has no model files, no selected model candidate, no licence approval, and no verified language support.

## Privacy and delivery rules

- Packs are optional and are never enabled by default.
- Delivery is through the Brightdesk-controlled local resource process. The manifest cannot request a third-party runtime download.
- Runtime network access is not required. Provenance and evidence URLs are references for human review only; they are not fetch instructions.
- Audio, transcripts, voice samples, and document content remain local.
- The schema pins Sherpa-ONNX to version 2.0.1 for this prototype contract. Any runtime change requires an explicit reviewed schema/compatibility change.
- No language claim in a manifest can be labelled verified. Upstream model claims remain claims until the separate Brightdesk evaluation and human-review requirements are met.

## Artifact integrity

Each artifact declares a safe relative POSIX path, role, byte size, and lowercase SHA-256 digest. The validator rejects absolute paths, dot segments, Windows separators and drive prefixes, duplicate paths (case-insensitive), incorrect aggregate sizes, and symlinked files.

The manifest check verifies that metadata is internally consistent. When an artifact directory is supplied, the verifier streams each file through SHA-256 rather than loading model weights into memory, and checks the declared size and digest. This detects file mismatch; it does not establish publisher authenticity. A separate trusted provenance/signature and intake review is still required before distribution.

## Approval gate

A pack cannot be marked approved for local delivery unless it has at least one artifact, an independently reviewed SPDX licence, explicit sample format/rate/channel requirements, and at least one provenance source. Restricted material cannot be approved. The example remains research-only until real candidate resources have passed those checks.

## Validation

Use the repository's pinned Node.js version, 24.22.2.

- Validate the example manifest: npm run validate:model-packs
- Run all regression tests: npm test
- Validate an installed pack and its files: npm run validate:model-packs -- --files-root path/to/pack-directory

The optional file-verification argument checks the paths listed in the selected manifest. The default example contains no artifacts, so it verifies metadata only.

This contract does not implement model downloading, installation, signature verification, runtime loading, microphone capture, or model-quality evaluation. Those remain separate engineering and release gates.
