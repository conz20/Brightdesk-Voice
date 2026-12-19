# Brightdesk Voice native host

**Status:** Linux, Windows x64 and macOS Apple Silicon native-host prototypes build successfully. The isolated Moonshine v0.1.6 adapter is unit-tested and integration-tested with a deterministic native C-ABI fixture. The shared capture-buffer → worker → recogniser → transcript/finalise pipeline and Cancel cleanup are exercised by tests. The native host is not yet wired to start live microphone capture; Start remains fail-closed with model-unavailable. This is not a hardware-validated or customer-ready release.

## What it currently does

- Implements the V1 JSON-lines process startup/ready message and a bounded 64 KiB line reader.
- Validates exact request envelopes, request IDs, supported commands, BCP 47 syntax and opaque session/device IDs.
- Implements listInputDevices by enumerating the microphone-only CPAL device snapshot.
- Rejects a valid Start request with model-unavailable. No live microphone stream or protocol transcript events are opened.
- Contains an isolated Moonshine Voice v0.1.6 C-API adapter in src/moonshine.rs; it validates the runtime version, uses bounded local model paths, maps streaming revisions and frees stream/transcriber handles.
- The loader is crate-private and has no production caller. It expects an already-admitted local runtime and model directory.

## Official Moonshine v0.1.6 asset pins

The official runtime archives and eight Tiny English streaming model files were verified by [asset workflow run #50434663952](https://github.com/conz20/Brightdesk-Voice/actions/runs/50434663952) for commit 86d942b85cdeb38e155cf33e4f8b59b0a386b081. The verifier checks published runtime archive SHA-256, exact model byte lengths, upstream CRC32C and the committed per-file SHA-256 values.

The English Tiny streaming model has eight files totalling **45,398,523 bytes**. Each file's SHA-256 and upstream CRC32C is recorded in data/moonshine-voice-v0.1.6-assets.json.

Runtime archive pins:
- Linux x86_64: SHA-256 0e6074838d47f174b0188533f1819d502f376e77dccb771df5c09380737b76ec. Ships libmoonshine.so and libonnxruntime.so.1.
- Windows x86_64: SHA-256 9e33fa88c1dd627314072ffe005af94888515c534cc599617462bc72ed3770f3. Ships moonshine.lib, moonshine-utils.lib, bin-tokenizer.lib, ort-utils.lib, onnxruntime.lib and onnxruntime.dll.
- macOS arm64: SHA-256 809555a4e2c9a6972c0960a4cbf08b95121763ca17bce69f817adaac3b804fd0. Ships libmoonshine.a.

The current adapter uses libloading, so it can only directly load a shared library. Linux's archive includes one. Windows and macOS ship static libraries; Brightdesk must build a small shared shim or link those libraries into the native host for those platforms. Windows also needs the ONNX Runtime DLL present and loaded securely. The cross-platform CI currently compiles the host and validates the adapter code, but does not link or run the official upstream libraries.

The asset-evidence workflow artifact is 17286874985, SHA-256 d2d44316a9e208b0c09f254ab1deadfa598aedefde78ef04656e159ab522d80b; it expires 26 December 2026.

## Licensing and redistribution boundary

The release archives contain no separate licence/NOTICE members. The pinned upstream root licence identifies Moonshine code outside core/third-party as MIT and the English streaming STT model as MIT. A preliminary collection of the exact source-tree licence files is stored in [THIRD-PARTY-NOTICES-MOONSHINE-v0.1.6.md](../THIRD-PARTY-NOTICES-MOONSHINE-v0.1.6.md).

This is not final redistribution clearance. ONNX Runtime's transitive third-party notices, binary build provenance, target-native system libraries, security advisories and the full runtime archive contents must be reviewed before shipping these archives. Do not bundle the runtime or weights into customer releases until that is complete.

## GitHub-hosted native build verification

- **Linux x64:** [run #50433738756](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738756) passed 165 Node tests, 264 shared Rust tests, 20 native-host tests, C-ABI fixture, Clippy and offline release build.
- **Windows x64 and macOS Apple Silicon:** [run #50433738762](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738762) passed both builds. Windows passed 159 Node tests (6 platform-specific skips), 264 shared Rust tests, 19 native-host tests, Clippy and x64 release build. macOS passed 165 Node tests, 264 shared Rust tests, 20 native-host tests, C-ABI fixture, Clippy and arm64 release build.

## Next implementation gates

1. Finish complete dependency, binary provenance, NOTICE and security review.
2. Build the Linux shared-library packaging path and Windows/macOS static link or shim path against the official archives.
3. Stage and admit the eight model files through signed, per-file SHA-256-verified local model-pack admission.
4. Wire native-host Start/Stop/Cancel to explicit CPAL device selection, DictationSession, the model runtime and typed partial/final transcript events.
5. Run inference against a permitted speech sample and hardware-test permissions, device loss, cancellation and offline operation on Windows, macOS and Linux.
6. Only then add immutable shared-package pins and product-specific insertion adapters to the ten products. Keep customer controls disabled until those builds and hardware tests pass.

## Locked build

Use Brightdesk's pinned Rust/Cargo 1.100.1 toolchain and run cargo fetch --manifest-path native-host/Cargo.toml --locked, cargo test --manifest-path native-host/Cargo.toml --locked, and cargo build --manifest-path native-host/Cargo.toml --locked --release.

The native-host lockfile SHA-256 is 567a2eec200aef3d2836fb2ee318e008e09704b14b9d14021984f1ea5ff2d209.
