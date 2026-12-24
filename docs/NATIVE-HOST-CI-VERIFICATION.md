# Native-host CI, runtime asset and dependency evidence

**Scope:** Linux, Windows x64 and macOS Apple Silicon build/test evidence for Brightdesk Voice, plus independent checksums for official Moonshine v0.1.6 runtime/model inputs. This does not prove real microphone capture, inference against Moonshine weights or customer release readiness.

## Native-host platform builds

Linux [run #50433738756](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738756) passed: 165 Node tests; 264 shared Rust tests; 20 native-host tests; formatting, locked dependencies, C-ABI fixture, warnings-denied Clippy and offline release build.

Windows x64 and macOS Apple Silicon [run #50433738762](https://github.com/conz20/Brightdesk-Voice/actions/runs/50433738762) passed:
- Windows x64: 159 Node tests passed, 6 OS-specific Node tests skipped, 0 failed; 264 shared Rust tests; 19 native-host tests; formatting, warnings-denied Clippy and release build passed.
- macOS arm64: 165 Node tests; 264 shared Rust tests; 20 native-host tests; C-ABI fixture, formatting, warnings-denied Clippy and release build passed.

Windows currently does not run the native C-ABI fixture; its portable adapter tests and host build pass. The Windows static libraries still require a link/shim integration and a DLL fixture test.

`native-host/Cargo.lock` is committed, and every native-host step and product build uses it with `--locked`.

## Official runtime and model checksums

[Asset verification run #50434663952](https://github.com/conz20/Brightdesk-Voice/actions/runs/50434663952) passed on Node.js 26.14.0 for commit 86d942b85cdeb38e155cf33e4f8b59b0a386b081. It downloaded the official release/model files to a temporary runner directory, verified them and removed the temporary files. It did not execute the runtime or package any binary.

Official runtime archive pins:

| Target | Archive size | SHA-256 |
|---|---:|---|
| Linux x86_64 | 14,692,231 bytes | 0e6074838d47f174b0188533f1819d502f376e77dccb771df5c09380737b76ec |
| Windows x86_64 | 26,893,671 bytes | 9e33fa88c1dd627314072ffe005af94888515c534cc599617462bc72ed3770f3 |
| macOS arm64 | 27,367,977 bytes | 809555a4e2c9a6972c0960a4cbf08b95121763ca17bce69f817adaac3b804fd0 |

The release archives differ by platform. Linux supplies libmoonshine.so and libonnxruntime.so.1; Windows supplies multiple static .lib dependencies and onnxruntime.dll; macOS arm64 supplies libmoonshine.a. The current Rust adapter dynamically loads a shared library, so native linking/shims are still required on Windows and macOS.

The official Tiny English Streaming model contains eight files, totalling 45,398,523 bytes. The committed manifest data/moonshine-voice-v0.1.6-assets.json now records each file's exact size, upstream CRC32C and measured SHA-256. The verifier requires all three values on each subsequent run.

The verification artifact is 17286874985, SHA-256 d2d44316a9e208b0c09f254ab1deadfa598aedefde78ef04656e159ab522d80b; it expires 26 December 2026.

## Licensing and notices

The official archives contain no separate licence/NOTICE entries. The pinned Moonshine LICENSE identifies source outside core/third-party as MIT and English streaming STT models as MIT. The repository now contains the exact pinned source-tree notice texts in [THIRD-PARTY-NOTICES-MOONSHINE-v0.1.6.md](../THIRD-PARTY-NOTICES-MOONSHINE-v0.1.6.md).

That collection is preliminary, not a completed SBOM or redistribution clearance. ONNX Runtime transitive third-party notices, the precise binary contents/build provenance, target-native system dependencies and security advisories still need review. Runtime/model archives have not been bundled into Brightdesk.

## What the current test suite proves

The deterministic native C-ABI fixture exercises symbol resolution, runtime version check, PCM submission, partial-to-final transcript revisions and exactly-once stream/transcriber cleanup. It also drives the existing capture-buffer → resampling worker → recogniser → final transcript path through DictationSession, plus active cancellation. It does not run inference against real Moonshine runtime/model files or capture physical microphone data.

## Still outstanding

- Build/link the official Linux dynamic library and its ONNX runtime dependency into the application-managed directory with a safe loader path.
- Add the Windows static link/shim with the bundled ONNX runtime DLL; add a real Windows native ABI fixture.
- Add the macOS arm64 static link/shim and required Apple frameworks.
- Complete runtime and ONNX third-party notice/security review.
- Add signed local model-pack admission and per-file SHA-256 enforcement at runtime.
- Connect the native-host JSON-lines Start/Stop/Cancel protocol to CPAL, DictationSession, the Moonshine recogniser and typed partial/final events.
- Validate real inference against an approved local speech sample and test physical microphones/permissions/device loss/offline behavior on all three operating systems.
- Add immutable shared-package dependencies and product-specific insertion adapters only after the shared engine is release-ready.

The native host's Start command now runs dictation when the product passes its installed dictation folder, and checks every model file against its pinned hash first; without the folder it still returns model-unavailable and the microphone stays closed. See [Offline dictation](../README.md#offline-dictation--implementation-and-release-status).
