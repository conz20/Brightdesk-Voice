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

Each artifact declares a safe relative POSIX path, role, a positive JavaScript-safe integer byte size, and lowercase SHA-256 digest. The aggregate `total_size_bytes` must also be a non-negative JavaScript-safe integer. The validator rejects absolute paths, dot segments, Windows separators and drive prefixes, Windows-reserved filename characters and control characters, reserved device names (including CONIN$ and CONOUT$ console devices, names followed by extensions, and names after ASCII-space trimming before an extension such as `CON .txt`), names beginning or ending with an ASCII space, names ending with a period, duplicate paths using a pinned Unicode 15.1.0 default full case-fold mapping plus NFC normalization, incorrect aggregate sizes, and symlinked files. The fold table uses the default non-Turkic C and F mappings from the Unicode Character Database and is committed under `scripts/data/case-folding-15.1.0.txt`; it is loaded locally and never fetched at runtime. This includes one-to-many mappings such as sharp-s and ligatures, as well as script-specific mappings such as Greek sigma and Cherokee. The original artifact paths are preserved; only internal comparison keys are folded. This is a conservative, version-pinned portability policy, not an attempt to reproduce any one filesystem's exact comparison rules. In particular, Apple's APFS documentation describes normalization-insensitive name handling and case-insensitive behavior based on Unicode 9.0, so Brightdesk's Unicode 15.1.0 policy may reject additional names that a particular APFS version would allow (https://developer.apple.com/library/archive/documentation/FileManagement/Conceptual/APFS_Guide/FAQ/FAQ.html). The supplied pack root must itself be a real directory, not a symbolic link. Files are checked for symbolic links and regular-file type before opening, then opened through non-blocking file descriptors with no-follow protection where the platform supports it. This prevents a substituted FIFO or other special file from hanging verification. After opening, the verifier resolves the path again and confirms that it still identifies the same file as the opened descriptor and remains within the permitted pack directory. File type and size are checked on the opened handle before reading or hashing. After hashing, the pathname is resolved again to ensure it still identifies the same opened file, detecting replacement of a parent directory while hashing is in progress.

The manifest check verifies that metadata is internally consistent. When an artifact directory is supplied, the verifier streams each file through SHA-256 rather than loading model weights into memory, and checks the declared size and digest using the same opened file handle to reduce symlink-swap risk.

Approved packs also require a detached Ed25519 signature over the exact manifest file bytes. The signature file is stored at the safe relative path in the manifest and is checked against a locally provisioned trusted keyring outside the model-pack directory. A model pack cannot provide its own trust root: the validator rejects a keyring path inside the pack. Every keyring entry is checked, not only the key selected by the pack: key IDs must be unique, each PEM must contain exactly one base64-valid public-key block (never private-key material), and every key must actually be Ed25519. The selected key must also be active and explicitly authorised for model-pack signing. Revoked or unknown selected keys fail closed. Manifest, signature, and signature-parent paths reject symlinks. Neither the keyring nor a signature can be fetched from the model pack's provenance URLs. Protecting and updating the installed trusted keyring is part of Brightdesk's controlled resource process.

A valid signature authenticates the manifest against a trusted signing key. It does not independently establish that a model is safe, lawful, or accurate; licence, provenance, quality, and human-review gates remain separate.

## Approval gate

A pack cannot be marked approved for local delivery unless it has at least one artifact, an independently reviewed SPDX licence, explicit sample format/rate/channel requirements, at least one provenance source, and detached Ed25519 signature metadata. The command-line validator additionally requires the pack files and a trusted local keyring, then verifies the actual signature before reporting an approved pack as validated. Restricted material cannot be approved. The example remains unsigned and research-only.

## Validation

Use the repository's pinned Node.js version, 24.22.2.

- Validate the example manifest: npm run validate:model-packs
- Run all regression tests: npm test
- Validate an installed pack, its files, and its detached signature: npm run validate:model-packs -- path/to/manifest.json --files-root path/to/pack-directory --trusted-keyring path/to/brightdesk-trusted-keyring.json

The CLI accepts one manifest path and each supported option at most once. Unknown options, missing option values, and multiple manifest paths are rejected rather than ignored. Manifest and trusted-keyring JSON files are limited to 1 MiB and are size-checked before parsing. The validator reads them through file descriptors, checks that the file remains unchanged during the bounded read, and confirms that opened files still resolve to their expected trusted directory boundary. Artifact hashes are also calculated through the opened descriptor; the verifier counts streamed bytes and requires the count to match the original file size. File identity, size, and nanosecond modification/change timestamps are checked again after hashing so truncated reads or mutation during digest calculation fail verification.

The optional file-verification argument checks the paths listed in the selected manifest. The default example contains no artifacts, so it verifies metadata only.

This contract does not implement model downloading, installation, trusted-keyring provisioning, runtime loading, microphone capture, or model-quality evaluation. Those remain separate engineering and release gates.
