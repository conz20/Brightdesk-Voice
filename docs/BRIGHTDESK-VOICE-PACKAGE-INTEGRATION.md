# Brightdesk Voice package and ten-product consumption

**Status:** the shared JavaScript/Electron bridge is merged in [PR #61](https://github.com/conz20/Brightdesk-Voice/pull/61). The native-host Moonshine adapter, runtime/model pins and verification are in draft [PR #66](https://github.com/conz20/Brightdesk-Voice/pull/66). Linux, Windows x64 and macOS Apple Silicon native-host builds have passed. Official Moonshine v0.1.6 runtime archives and all eight Tiny English streaming model files have also passed hash/size checks.

## Shared package

The root package is named @brightdesk/voice and exposes provider-neutral validation, fixed IPC channels, Electron main/preload adapters, bounded native engine process adapter and product-owned insertion lease contract. Product renderers should consume only window.brightdeskDictation.

## Stable dependency pin

Do not add a Git dependency on draft PR #66 to product package files. Wait until live native-host capture/inference, runtime/model admission, notices/security review and platform acceptance are complete. Then install the merged package by immutable commit SHA or signed release tag.

## Product wiring pattern

Each product's trusted Electron main process resolves its packaged native host, creates the native engine adapter, registers the trusted main/preload bridge for its exact editor WebContents, and cancels on owner navigation/destruction. Each product owns only its editor insertion lease. The shared engine never receives document contents, cell data, task/list/record data or DOM selections.

## Current release boundary

- The native host runs dictation with the installed Moonshine model when the product passes `dictationDirectory`; see [Offline dictation](../README.md#offline-dictation--implementation-and-release-status). Without that folder Start still returns `model-unavailable`.
- `prepareNativeHost` stages the runtime and model in `dictation/` at build time, each file checked against its pin. Linux x64 is the only build with a loadable runtime so far.
- Official runtime archives and eight Tiny English model files are hash/size/CRC verified and committed to the asset manifest. Model bytes total 45,398,523; no binaries are included in the Brightdesk repo or product packages.
- Linux runtime archive provides a shared Moonshine library; Windows provides static libraries plus an ONNX Runtime DLL; macOS provides a static archive. The current dynamic-loader path needs Windows/macOS platform link shims.
- Runtime archives contain no separate licence/NOTICE files. Upstream licence texts are collected in THIRD-PARTY-NOTICES-MOONSHINE-v0.1.6.md, and the ONNX Runtime 1.23.2 licence and third-party notices are in `licenses/`; the pack ships all three. Binary provenance review remains open.
- No product repo currently consumes the shared Voice package. Pages and Sheets still have their older separate prototypes; the other eight products do not yet have this shared engine wired in.

Show a product's Dictation control only when `getCapabilities` reports `dictation: true`, and only once that product's text insertion passes its own tests. Physical-microphone acceptance and the macOS and Windows runtime builds are still open.
