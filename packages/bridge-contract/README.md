# Brightdesk Voice V1 bridge contract

This package contains dependency-free validation and a host-side session-controller prototype shared by trusted Brightdesk desktop hosts and product adapters.

## Exports

- `validateDictationStartRequest(request, options)` validates the exact product-to-host start payload. If `approvedLanguageTags` is supplied, it must be a `Set` of canonical tags and the requested language must be present.
- `validateDictationEvent(event)` validates a single host-to-renderer event against the V1 event shape and payload limits.
- `DictationEventStream` validates one session's event ordering, segment revision progression, final-segment immutability and single terminal transition. Event sequence values must increase; transport gaps are permitted.
- `createDictationHostController(options)` provides host-side per-window session ownership, start/stop/cancel lifecycle orchestration, bounded startup-event buffering, provider-event validation and owner-only event delivery. It requires host-supplied sender validation, stable owner resolution, approved language tags, a synchronous event sender and a provider-neutral session factory.

## Security boundary

Validation is a second line of defence, not an IPC authorization mechanism. The host controller does not know Electron's security configuration. Its `isTrustedSender` dependency must verify the actual top-level sender frame and exact allowed origin; `getOwnerKey` must return the stable `webContents` object only after that check. The trusted main process must register fixed IPC channels, expose only a narrow `contextBridge` API, and call `ownerDestroyed` when the window closes.

Do not expose `ipcRenderer`, arbitrary channel names, native handles, model paths or raw audio to renderers. Do not send audio samples or document/editor content through this contract. The provider adapter may emit only validated partial/final transcript segments and content-free degradation codes.

The controller does not register Electron IPC handlers or preload APIs. It is not connected to Rust, microphone capture, a production recognizer, any product adapter or editor insertion. See [the host-controller prototype and integration requirements](../../docs/DICTATION-HOST-CONTROLLER.md).

## Tests

- `tests/dictation-bridge-contract.test.mjs`
- `tests/dictation-host-controller.test.mjs`

The repository-wide command is `npm test`; the complete JavaScript check is `npm run check`. Run them using the repository-pinned Node.js 26.14.0 toolchain. A static review or test run under a different Node version is not a passing exact-head result.

## Not implemented by this package

This package does not open a microphone, load an ASR model, communicate with Rust, register Electron main-process IPC handlers, provide an Electron preload bridge, insert text into an editor, or make any Brightdesk product integrated. Those remain separate required implementation and acceptance gates.
