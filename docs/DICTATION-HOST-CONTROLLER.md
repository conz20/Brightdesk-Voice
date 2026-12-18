# Dictation host-controller prototype

**Status:** implementation prototype in draft PR #58; exact-head tests have not been run.  
**Scope:** trusted host-side session ownership and typed event routing. This is not a production Electron IPC bridge or a working microphone-to-text feature.

## What is implemented in the prototype

The dependency-free Node module at `packages/bridge-contract/host-controller.mjs` builds on the V1 validator and per-session event-stream guard.

- It validates a start request against a host-supplied, locally approved language-tag set. The request contains only a language tag and a device choice; document text, editor targets, raw audio and model paths are rejected.
- It binds one active session to one stable owner key (intended to be the creating Electron `webContents`) and rejects commands from other windows.
- It reserves the owner before asynchronous session creation, preventing rapid duplicate Start calls from creating competing sessions.
- It limits active sessions to ten by default, one per owner, and supports an explicit lower host limit.
- It emits the V1 `started` event only after the session adapter confirms a supported recognition mode. Provider output produced during startup is held in a bounded queue and delivered only after `started`.
- It validates provider events, owns the event sequence, enforces one terminal event, and sends validated events only to the owning window.
- Stop permits final segment events before `stopped`. Cancel, failed startup, send failure and owner destruction close the session and trigger best-effort cleanup.
- A session can be cancelled while setup or capture startup is pending. A late successful start result cannot reopen the event stream or emit `started` after cancellation has won.
- The host controller retains only ephemeral session/segment metadata. It does not persist audio, transcript history or document content.

## Adapter contract

The host supplies these dependencies when creating the controller:

| Dependency | Required behavior |
|---|---|
| `isTrustedSender(sender)` | Verify the actual Electron IPC sender is from the expected top-level frame and allowed application origin. Do not trust a renderer-provided ID or URL. |
| `getOwnerKey(sender)` | Return the stable `webContents` object only after sender validation. |
| `sendEvent(ownerKey, event)` | Synchronously send the typed event to that owner on one fixed allow-listed event channel. Never broadcast. |
| `approvedLanguageTags` | Non-empty set of canonical tags admitted by local model/locale evidence. |
| `createSession({ request, signal, onEvent })` | Allocate a provider-neutral session adapter. It must not open the microphone until `session.start()` is called. Honour the abort signal during setup. |
| `session.start()` | Resolve only after capture start is confirmed, returning exactly `{ recognitionMode: "streaming" | "utterance" }`. |
| `session.stop()` | Stop capture and await all final events before resolving. |
| `session.cancel()` | Cancel capture/recognition and discard provisional provider work. |
| `session.dispose()` | Optional final resource cleanup after terminal completion. |

The provider callback accepts only `partial`, `final` and `degraded` typed payloads. It cannot assign the V1 session ID, sequence number or event type envelope fields. Raw PCM, model handles, arbitrary IPC channel names and editor/document data are not valid provider events.

## Required Electron integration (not implemented here)

The controller is called only from trusted main-process handlers. Each handler must pass an IPC sender context that lets `isTrustedSender` verify the sender's top-level frame/origin. The owner key should be the stable `event.sender` webContents object, not the transient IPC event or a renderer-supplied identifier.

The Electron integration still needs to:

1. Register only fixed start/stop/cancel IPC handlers in the main process.
2. Verify `event.senderFrame` is the expected main frame and its URL uses the exact permitted application origin before resolving the owner key.
3. Return a frozen, narrow `contextBridge` API; do not expose `ipcRenderer`, arbitrary channels, Node APIs or native objects.
4. Subscribe/unsubscribe to one typed event channel and deliver only to the session owner's `webContents`.
5. Call `ownerDestroyed(webContents)` when the window is destroyed, and connect host shutdown to cancellation of all remaining sessions.
6. Implement the internal Rust/native transport without sending PCM or native pointers through renderer IPC.

This prototype does not register Electron handlers, import Electron, create a preload API, connect the Rust crates, open a microphone, load an ASR model, or insert text into any Brightdesk product.

## Tests and acceptance

Focused tests are in `tests/dictation-host-controller.test.mjs`. They cover sender rejection, per-window ownership, duplicate starts, approved-language/request validation, startup event ordering, stop/final sequencing, startup cancellation, envelope spoofing and owner destruction.

The repository's required checks are:

```bash
npm run check
cargo fmt --all -- --check
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

The exact Node.js 26.14.0 and Rust 1.100.1 checks are not yet verified for this PR head. A local test run under another Node version is not a substitute. The controller must also be exercised inside the actual Electron host, then verified with native capture and product integration tests before any product or release claim.
