# Ten-product Brightdesk Voice integration audit

**Audit date:** 18 December 2026  
**Scope:** the ten Brightdesk desktop product repositories only. Brightdesk-Voice remains shared infrastructure, not an eleventh product.  
**Purpose:** establish a verified baseline for replacing duplicated speech prototypes with one trusted, local-first Brightdesk-Voice engine.

## Executive result

The ten product repositories are reachable and use `main` as their default branch. The audit found:

- **2 products with legacy dictation prototypes:** Brightdesk Pages and Brightdesk Sheets.
- **8 products with no detected dictation runtime integration:** Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace.
- **0 products verified as consumers of the shared Brightdesk-Voice Rust crates or the proposed version-1 product bridge.**
- **0 products approved as having working shared-engine dictation.**

This is a repository/code audit, not a runtime test. Absence of a matching source file or code-search result is not proof that no experimental work exists on an unindexed branch.

## Repository baseline

| Product | Default branch | Current repository evidence | Shared Voice status |
|---|---|---|---|
| Pages | `main` | `src/pages-dictation.js`, `src/speech-*`, `src/preload.js`, `src/main.js`; local Sherpa/Moonshine worker | Not integrated; legacy prototype must be replaced |
| Sheets | `main` | `src/frame/frame-dictation.js`, `src/frame/speech-*`, `src/frame/desktop-frame.js`, `src/preload.js`; local Sherpa/Moonshine worker | Not integrated; legacy prototype must be replaced |
| Decks | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| Notes | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| Database | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| Forms | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| Lists | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| Planner | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| To Do | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |
| Workspace | `main` | Electron main/preload present; no product speech runtime files found in main tree | Not integrated |

The product repositories are:
- `conz20/Brightdesk-Pages`
- `conz20/Brightdesk-Sheets`
- `conz20/Brightdesk-Decks`
- `conz20/Brightdesk-Notes`
- `conz20/Brightdesk-Database`
- `conz20/Brightdesk-Forms`
- `conz20/Brightdesk-Lists`
- `conz20/Brightdesk-Planner`
- `conz20/Brightdesk-To-Do`
- `conz20/Brightdesk-Workspace`

## Findings: Pages and Sheets

Both existing prototypes implement substantially the same independent pipeline:

1. Product renderer requests microphone permission through a temporary main-process arm/disarm operation.
2. Renderer calls `navigator.mediaDevices.getUserMedia()` and creates an AudioContext/AudioWorklet.
3. PCM sample arrays cross Electron IPC to a product-local speech service.
4. A product-local utility worker loads `sherpa-onnx` and the Moonshine Tiny English model and performs offline utterance recognition.
5. Product-specific renderer code inserts the returned text.

Relevant source paths:
- Pages: `src/pages-dictation.js`, `src/speech-capture-worklet.js`, `src/speech-segmenter.js`, `src/speech-service.js`, `src/speech-worker.js`, `src/speech-model.json`, `src/main.js`, `src/preload.js`.
- Sheets: `src/frame/frame-dictation.js`, `src/frame/speech-capture-worklet.js`, `src/frame/speech-segmenter.js`, `src/frame/speech-service.js`, `src/frame/speech-worker.js`, `src/frame/speech-model.json`, `src/frame/desktop-frame.js`, `src/preload.js`.

These prototypes are not the approved shared architecture. In particular, they open the microphone in the renderer and pass raw PCM sample arrays through Electron IPC. They must not be copied into the other eight products or extended as the shared engine.

Until the native capture + approved local recognizer + narrow bridge are ready, retain the current product code only as legacy/reference implementation. Do not present it as shared Brightdesk-Voice integration. The migration must remove its duplicated capture and recognition path after the replacement is tested.

## Product insertion ownership

The engine must not receive document contents, record data, cell values, task data, DOM nodes, selections or editor target identifiers. Each product adapter owns its insertion lease and editor-specific undo/replacement behavior.

| Product | First eligible insertion surface | Required target identity |
|---|---|---|
| Pages | Editable document text | Current document and stable text insertion anchor |
| Sheets | Selected cell or active formula editor | Sheet, cell and formula-editor identity |
| Decks | Active text box; speaker notes later | Presentation, slide and text-object identity |
| Notes | Editable note body; title later | Note and insertion position |
| Database | Focused text field in an active record | Database, record and field identity |
| Forms | Focused response or form-authoring field | Form and field identity |
| Lists | Item title or editable item details | List, item and field identity |
| Planner | Task title, description or notes | Plan, task and field identity |
| To Do | Task title or notes | List, task and field identity |
| Workspace | Focused text-entry surface | Workspace object and field identity |

A surface remains unavailable until its adapter can prove stable target tracking, Unicode insertion, partial/final replacement (or final-only insertion), cancellation, and normal product undo behavior.

## Shared product-owned insertion lease

The package now also exports `TranscriptInsertionSession` from `@brightdesk/voice/insertion`. It takes an editor-owned lease supplied by a product adapter and only calls that lease with typed transcript segments. It never gets DOM nodes, document bodies, cell contents, record data, task data or a target identifier.

It supports provisional segment insert/replace, final commit, session cancellation/failure rollback of provisional text, and stop-time finalisation of any remaining provisional segment. The lease must validate that the original target remains current; it is never retargeted to whichever control gets focus later. Eight fake-lease regression tests cover this behavior. This is shared infrastructure only—no product adapter has been implemented.

## Required shared architecture

The single integration path is:

```text
Product UI + product-owned insertion adapter
       │ versioned typed commands / transcript events
       ▼
Narrow contextBridge API
       │ allow-listed, sender-validated IPC
       ▼
Trusted Electron host
       │ private native transport
       ▼
Brightdesk-Voice Rust control plane
       ├── CPAL microphone capture
       ├── bounded audio handoff
       └── approved local recognition provider
```

Rules:
- Only the trusted host/native layer opens or enumerates microphone devices. No product renderer `getUserMedia`.
- Raw PCM, model paths, native pointers, recognizer objects and document content never cross the product bridge.
- The renderer receives versioned state and transcript events only.
- Start is user-initiated; the active state is visible and accessible; stop and cancel remain available.
- Audio is transient and bounded. No recording, cloud inference, transcript history, telemetry, customer-text upload or background capture.
- Product windows must not redirect dictated text to another window or whichever field later receives focus.
- The engine must not silently substitute an unapproved language/model or device.

The current contract is documented in [DICTATION-PRODUCT-API.md](DICTATION-PRODUCT-API.md). The Rust capture/session and one-button prototypes are still engineering foundations; there is not yet a complete native host bridge or admitted production ASR provider/model.

## Integration sequence and acceptance gates

### Gate 0 — shared engine foundation
- Complete review and exact-head Rust formatting, tests and Clippy for the stacked CPAL/session/control changes.
- Finish CPAL transitive/native licence and security review.
- Verify the native build can run without network access using pre-provisioned, independently hashed inputs.
- Keep Sherpa-ONNX and Moonshine candidates unadmitted until their native runtime, model rights, offline delivery and quality are independently accepted.

### Gate 1 — trusted host bridge
- Implement a versioned native-host protocol around the Rust session lifecycle.
- Add strict request/event schemas, sender/session ownership checks, event sequence validation and content-free error mapping.
- Add cancellation, shutdown, device-loss and duplicate-start tests.
- Demonstrate that raw PCM never crosses renderer IPC.
- Package and test the native host for Windows, macOS and Linux.

### Gate 2 — first product migration (Pages)
- Replace the Pages renderer microphone and local Sherpa worker with the shared bridge.
- Preserve Pages' native text insertion/undo behavior through a product-owned adapter.
- Test focus changes, document closure, read-only state, IME composition, cancellation, Unicode and final-only insertion.
- Remove old model download/preparation and local speech worker paths only after the new path passes acceptance.

### Gate 3 — second product migration (Sheets)
- Replace the duplicate Sheets renderer microphone and local worker with the same bridge.
- Bind insertion to the selected cell/formula editor and prevent redirection to another cell.
- Test formulas, cell navigation, edit-mode exit, cancellation, Unicode and undo.

### Gate 4 — remaining product adapters
Migrate Decks, Notes, Database, Forms, Lists, Planner, To Do and Workspace one product at a time. Each adapter must have its own focused tests and an explicit eligible-surface list. Do not add a button that appears functional when the shared runtime/model is unavailable.

### Gate 5 — suite-wide acceptance
- Verify the same engine/bridge version is consumed by all ten product repositories.
- Verify exactly one microphone owner per product process and one active session per process.
- Run the full ten-product automated suite and Windows/macOS/Linux packaging/device acceptance.
- Update the compatibility matrix with commit SHAs and test evidence before claiming any product or language is supported.

## Current status

| Layer | Status |
|---|---|
| Shared Rust audio/core contracts | Present; review/validation remains open |
| CPAL capture adapter | On draft review branch; exact-head and hardware validation remain open |
| One-button/session prototypes | On stacked draft branches; exact-head validation remains open |
| Production local ASR provider/model | Not admitted |
| Trusted Electron main/preload V1 adapter | Implemented as reusable ESM/CommonJS package on a draft Voice integration branch; not installed in product repositories |
| Rust native-host JSON-lines executable / CPAL adapter | Enumerates input devices, runs offline dictation with the installed Moonshine model (Linux x64 packaged), and refuses Start with `model-unavailable` where no dictation folder is installed. See [Offline dictation](../README.md#offline-dictation--implementation-and-release-status) |
| Production local ASR provider/model | Not admitted |
| Pages shared-engine adapter | Not implemented; legacy prototype only |
| Sheets shared-engine adapter | Not implemented; legacy prototype only |
| Other eight product adapters | Not implemented |
| Ten-product acceptance | Not run |

**Do not mark any product as integrated or dictation as working until its adapter is connected to the approved shared runtime and its acceptance gates pass.**
