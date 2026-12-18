# Brightdesk Voice V1 bridge contract

This package contains dependency-free runtime validation shared by trusted Brightdesk desktop hosts and product adapters.

## Exports

- `validateDictationStartRequest(request, options)` validates the exact product-to-host start payload. If `approvedLanguageTags` is supplied, it must be a `Set` of canonical tags and the requested language must be present.
- `validateDictationEvent(event)` validates a single host-to-renderer event against the V1 event shape and payload limits.
- `DictationEventStream` validates one session's event ordering, monotonically contiguous sequence numbers, segment revision progression, final-segment immutability and single terminal transition.

## Security boundary

Validation is a second line of defence, not an IPC authorization mechanism. The Electron host must still validate the sender frame/origin, bind each session to its creating webContents, authorize every command against that session, and send events only to that owner. Do not expose `ipcRenderer`, arbitrary channel names, native handles, model paths or raw audio to renderers.

This package intentionally has no microphone, IPC, native binding, audio, inference, file, network or persistence capability. The stream guard retains only ephemeral session sequence and segment revision metadata.

## Tests

The focused regression suite is `tests/dictation-bridge-contract.test.mjs`; the repository-wide command is `npm test`. Run it using the repository-pinned Node.js 26.14.0 toolchain. A successful local static review is not a substitute for an exact-head CI result.

## Not implemented by this package

This contract package does not open a microphone, load an ASR model, communicate with Rust, provide an Electron main/preload bridge, insert text into an editor, or make any Brightdesk product integrated. Those remain separate required implementation and acceptance gates.
