# Shared product-facing dictation API

**Review date:** 11 December 2026  
**Status:** proposed version-1 integration contract. The Rust draft now includes the shared one-button lifecycle, a recognizer-reported terminal-timeout event, worker polling, automatic capture shutdown, and final transcript retrieval. No production recognizer adapter currently emits the timeout event, and no Electron bridge, native binding, or product adapter is implemented yet.  
**Scope:** the ten existing Brightdesk desktop products on Windows, macOS and Linux.

## 1. Decision

Use one versioned, typed command-and-event contract between each Brightdesk product and the shared Brightdesk-Voice engine.

The product owns the dictation button, visible state, accessibility announcements, active editor target, and insertion behavior. Brightdesk-Voice owns microphone capture, bounded audio handling, local recognition, and session lifecycle. The engine returns transcript events; it never reads or edits a product document.

### One-button interaction requirement

Each product presents exactly one customer-facing **Dictation** button for microphone dictation. It is a single on/off toggle, not separate Start and Stop buttons and not a set of mode switches.

- The button is OFF when no dictation session is active. A mouse click is the primary manual action that requests session start. Standard keyboard activation (Space/Enter) and assistive-technology activation of that same native button must invoke the identical action; they must not create a second control or a background start path.
- While startup is pending, show a clear starting state and prevent repeated clicks from creating overlapping sessions.
- Show the button ON/listening only after the trusted host confirms that microphone capture has actually started.
- A mouse click on that same button while listening requests a normal stop and finalizes the current utterance. Standard keyboard and assistive-technology activation of the same button request the same stop action.
- While stopping is pending, show a stopping state and prevent duplicate stop requests.
- After stop, cancellation, start failure, capture failure, target loss, or shutdown, return the same button to OFF.
- The button's label, icon, active appearance, tooltip and accessible state must clearly communicate OFF, starting, listening and stopping. Use original Brightdesk artwork and wording while following familiar desktop dictation interaction conventions.
- Do not add a second customer-facing voice-command-mode toggle. Spoken punctuation and any supported safe commands are part of the active dictation experience and follow the command-safety rules in `VOICE-COMMANDS-DESIGN.md`.
- The button is a product-owned control. Mouse click is the primary start/stop interaction; standard keyboard and assistive-technology activation must call the same start/stop action. The Voice engine does not render product UI.

### Quiet normal operation and genuine errors

Dictation must feel calm and stay out of the user's way. A normal recognition event is not an error.

- Ordinary pauses, silence, a phrase boundary, an empty recognition result, an unrecognised phrase, or low-confidence speech do not open an error dialog, show an error banner, or emit a `failed` event. The session stays Listening while it is still active. Do not imply the microphone or application has failed just because no words appear.
- A phrase/utterance final result is normal progress. It does not stop the continuous session and does not change the button to Off.
- A user stop or recognizer-reported automatic timeout is a normal completion. Finish quietly, preserve accepted final text, return the button to Off, and use only a brief non-blocking completion status when useful.
- A `degraded` event is diagnostic, not a generic error. Do not show a modal dialog for it. A product may show a subtle, non-blocking notice only when a confirmed audio interruption means some speech may have been missed.
- Reserve the user-facing error treatment for a genuine failure that prevents a session from starting or continuing, or for a component that has actually stopped responding or crashed. Examples include microphone permission denied, no usable input device, device loss, model failure, recognition worker failure, or a confirmed frozen/unresponsive worker.
- A slow but still progressing recognition operation is not a freeze. Freeze detection must use a host-side liveness/heartbeat check that is independent of speech activity. Do not treat silence or a quiet room as a stalled worker, and do not invent a watchdog duration before it has been measured and documented.
- When a genuine failure occurs, stop safely, release the microphone, preserve already accepted final text where possible, return the Dictation button to Off, and show one short plain-language explanation with a practical next step. Never show stack traces, internal exception text, native backend messages, or dictated content.
- Invalid or repeated API commands such as an already-active start are rejected to the caller as control-flow results. They are not user-facing dictation errors and must not create an error popup.


### Microphone quality, background noise and sound feedback

Microsoft's speech API exposes audio-quality findings for background noise, no signal, input too loud/quiet, and speaking too fast/slow. Its Voice Access feature also provides distinct processing choices: no filtering, background-noise removal for non-speech sounds such as keyboard taps/knocks/door slams, and Voice Isolation for competing speakers/background noise. Brightdesk adopts the concepts, not Microsoft's Windows-only API or cloud service.

- The local recognizer may publish a typed `quality` snapshot with zero or more issues. This event is non-terminal and never means `failed`. An empty list clears earlier quality hints. Report only issues the local recognizer or an independently verified local analyser can actually detect; never infer background noise, no microphone signal, or speaking pace solely because no words were returned.
- Map Microsoft's known categories to Brightdesk's stable codes: `background-noise`, `no-microphone-signal`, `input-too-loud`, `input-too-quiet`, `speech-too-fast`, and `speech-too-slow`. Keep raw platform messages and audio samples inside the native process; never send audio or diagnostic recordings to the renderer.
- Present a brief, non-blocking visual hint only when the issue is actionable. Noise, silence and quality findings never stop a healthy session or turn into error dialogs.
- Do not play a beep, warning tone, chime, or other sound for background noise, silence, clipping, speech pace, or a no-match result. An optional user-controlled start/stop accessibility cue may be offered later, disabled by default; it must never be the only state signal.
- Keep the active microphone state visible in text and icon. A small local input-level meter and a user-invoked microphone check are product UI requirements; they must not save, replay or transmit audio.
- The current high-level `DictationSession::open()` default is **Automatic**. It uses the pinned local `sonora-ns` 0.3.0 noise suppressor at Low (6 dB) for mono 16 kHz f32 recognition input. It processes 10 ms frames on the worker, outside the microphone callback. Brightdesk converts normalised f32 samples to FloatS16 units for the library and converts them back afterwards.
- The current Automatic implementation keeps a single persistent low-strength suppressor for the session. Its internal noise estimate adapts over time, but the code does **not** currently classify sound sources, bypass processing in clean rooms, dynamically switch suppression levels, or implement transient suppression, Voice Isolation, AGC or echo cancellation. Clean-speech fidelity and noisy-environment quality are not yet independently measured.
- If the recognition sample rate is not 16 kHz, the current worker safely uses the original unprocessed input path. The shared session API supports an explicit `Off` mode; customer-facing filter selectors are not yet implemented.
- Longer-term options may include System default, No filtering, background-noise reduction at several validated strengths, and user-selected Voice Isolation only where an approved offline model exists. These are design targets, not claims of current product availability. Do not create remote voice profiles or download third-party models at runtime.
- Design tests must cover quiet/soft speech, steady noise, sudden non-speech sounds, competing speakers, wind/handling noise, room echo and mixed environments. Never use an aggressive gate that deletes quiet syllables. Clipped audio cannot be repaired after capture; provide calm visual input-level guidance.
- Avoid repeated prompts. Keep a current quality snapshot and show a hint only when a meaningful issue is first detected or materially changes. Clear it when the recognizer reports normal quality. No arbitrary noise threshold or minimum duration is selected without model/device testing.


### Automatic timeout and session completion

Use the documented Microsoft continuous-dictation completion pattern for this part of the experience. Do not invent a Brightdesk-only countdown or a user-facing timeout setting that Microsoft does not document.

- Keep phrase/utterance endpointing separate from the lifetime of the complete dictation session. A short end-of-utterance silence may finalize one recognized phrase while continuous dictation remains active.
- When the continuous recognizer reports its terminal inactivity/timeout completion (the Windows API reports `SpeechRecognitionResultStatus.TimeoutExceeded` when the user has stopped speaking), treat that as a normal automatic end of dictation, not a microphone or recognition error.
- Drain and preserve all completed, accepted transcript segments in order. Do not commit incomplete provisional text as final.
- Stop and release microphone capture, close the recognition session, and return the same Dictation button to **Off**.
- Display a brief, non-blocking status equivalent to Microsoft's “Automatic Time Out of Dictation” feedback. Do not show a confirmation dialog or require a separate resume control.
- The next deliberate click on the same Dictation button starts a new session, using the same start path as the first click.
- Do not hard-code a number of seconds based on Microsoft's speech endpointing defaults: those values govern recognition operations/phrase boundaries and are not documented as the full continuous-dictation inactivity duration.
- Normalize the provider's terminal timeout into one Brightdesk session-end reason so the same user-facing result is produced on Windows, macOS and Linux. Where a provider has no native timeout event, any equivalent local timeout policy must be separately reviewed and tested; it must not be guessed from the Word UI.
- The Rust contract exposes this as `RecognitionSessionEvent::AutomaticTimeout`. The worker polls for it even when the audio ring is empty, stops capture, discards samples queued after the terminal event, and uses the recognizer's `finish()` result for accepted final segments. The product host retrieves that finalization once and reports a stopped event with reason `automatic-timeout`.
- The production local recognizer adapter must still implement and verify the native terminal-timeout signal. Until then, this is supported session plumbing, not proof that customer dictation automatically times out on any platform.
- If the product loses or invalidates its insertion target before collecting the automatic finalization, it must cancel the session. Cancellation clears any unclaimed timeout finalization; it must never be delivered to a replacement editor, document or field.

#### Windows API compatibility note

- Microsoft's `Windows.Media.SpeechRecognition` exposes `SpeechRecognitionResultStatus.TimeoutExceeded`, but requires MSIX package identity. It is therefore not an allowed runtime dependency for Brightdesk's NSIS installers.
- Microsoft's in-process `System.Speech.Recognition.SpeechRecognitionEngine` can use installed recognizers and supports continuous `RecognizeAsync(RecognizeMode.Multiple)`. Its documented controls include initial-silence, end-silence and babble timeouts; its documented multiple-mode example continues until the caller stops recognition or closes the app. The published API does not document a matching terminal whole-session `TimeoutExceeded` event.
- Neither API is currently selected as the shared cross-platform solution. The provider-neutral timeout event remains the contract; a Windows-only API must not be presented as proof of macOS/Linux behavior.

References:
- [Windows.Media.SpeechRecognition timeout requirements and timeout types](https://learn.microsoft.com/en-us/windows/apps/develop/input/set-speech-recognition-timeouts)
- [System.Speech in-process recognizer and continuous mode](https://learn.microsoft.com/en-us/dotnet/api/system.speech.recognition.speechrecognitionengine?view=net-10.0-pp)
- [System.Speech recognition timeout properties](https://learn.microsoft.com/en-us/dotnet/api/system.speech.recognition.speechrecognitionengine?view=net-10.0-pp#properties)
- [Microsoft speech-recognition audio-quality problems](https://learn.microsoft.com/en-us/uwp/api/windows.media.speechrecognition.speechrecognitionaudioproblem?view=winrt-26100)
- [Microsoft guidance for handling audio-input quality issues](https://learn.microsoft.com/en-us/windows/uwp/ui-input/manage-issues-with-audio-input)
- [Voice Access background-noise removal and Voice Isolation](https://support.microsoft.com/en-us/accessibility/windows/voice-access/improve-speech-recognition-with-voice-access)
- [Word screen-reader dictation audio cues](https://support.microsoft.com/en-us/accessibility/word/use-a-screen-reader-to-dictate-a-document-in-word)

The same contract and familiar Microsoft-like interaction apply to Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To Do, and Workspace on Windows, macOS and Linux. Microsoft Dictation is a user-experience reference only; Brightdesk uses original names, icons, artwork and implementation. Voice remains internal infrastructure, not a separate customer application or an eleventh product.

## 2. Trust and process boundaries

The proposed Electron desktop path is:

```text
Product editor and dictation controls (renderer)
       │ typed commands and transcript events
       ▼
Narrow preload API (contextBridge)
       │ allow-listed, validated IPC
       ▼
Trusted product host / main process
       │ internal native binding
       ▼
Brightdesk-Voice control plane (Rust)
       ├── CPAL capture callback
       ├── bounded SPSC audio ring
       └── recognition worker → approved local recognizer
```

Rules:

- Only the trusted host/native layer may enumerate or open microphone devices. A renderer must not open a second microphone stream with browser media APIs.
- The renderer receives text and content-free state/error events only. Raw PCM, recognizer objects, native pointers, filesystem paths, model paths, and backend-specific errors never cross the product bridge.
- Expose dedicated methods through the preload bridge. Do not expose raw `ipcRenderer`, arbitrary channel names, or the native binding to renderer code.
- The main process validates the sender, the expected local application origin, the message schema, and the session owner before acting on a command. Events are sent only to the renderer that created that session.
- The exact Rust-to-Node native transport remains an implementation choice. Keep it behind this contract; do not make product code depend on CPAL or Sherpa types.
- Native capture and inference run away from the Electron main event loop. IPC handlers must remain responsive while a microphone is open or a model is decoding.

This topology follows Electron's documented context-isolation and narrow-API guidance. The bridge is not a general-purpose IPC tunnel.

## 3. Version-1 command contract

The following TypeScript is the proposed renderer-facing shape. It is a contract example, not committed application code.

```ts
export type DictationDeviceChoice =
  | { kind: "system-default" }
  | { kind: "explicit"; deviceId: string };

export interface DictationInputDevice {
  /** Opaque identifier for the current device-enumeration snapshot. */
  deviceId: string;
  /** Human-readable local device name. */
  label: string;
  isSystemDefault: boolean;
}

export interface DictationStartRequest {
  /** Explicit BCP 47 tag selected from the locally approved language list. */
  languageTag: string;
  device: DictationDeviceChoice;
}

export interface DictationStartAccepted {
  accepted: true;
  /** Created by the trusted host; never supplied by the renderer. */
  sessionId: string;
}

export type DictationCommandRejectionCode =
  | "session-already-active"
  | "invalid-session"
  | "invalid-command-state"
  | "invalid-request";

export interface DictationStartRejected {
  accepted: false;
  /** A quiet control-flow result, not a customer-facing dictation error. */
  code: DictationCommandRejectionCode;
}

export type DictationStartResult =
  | DictationStartAccepted
  | DictationStartRejected;

export interface BrightdeskDictationBridgeV1 {
  listInputDevices(): Promise<readonly DictationInputDevice[]>;
  start(request: DictationStartRequest): Promise<DictationStartResult>;
  stop(sessionId: string): Promise<void>;
  cancel(sessionId: string): Promise<void>;
  onEvent(listener: (event: DictationEvent) => void): () => void;
}
```

Contract requirements:

1. Subscribe to events before calling `start`. The host creates the session ID when it accepts a valid request. The start result means the request was accepted; it does **not** mean that the microphone has opened. A `started` event is emitted only after permission and capture startup succeed.
2. Expected command rejections return `{ accepted: false, code }` and do not throw, emit a `failed` event, or show a customer-facing error. Examples are an already-active session, stale session ID, invalid command state, or malformed request.
3. Once a request has been accepted, a genuine operational failure such as denied microphone permission, unavailable device, invalid model, or recognition-worker failure is delivered as a `failed` terminal event. These are actual problems that prevent dictation from starting or continuing; they are not ordinary silence/no-match/phrase-end results.
4. The host permits one active or starting dictation session per product process. A second start returns `{ accepted: false, code: "session-already-active" }`; it must not interrupt, replace, share the first session, or display an error popup.
5. `stop` finalises the current utterance, stops capture, drains bounded queued audio, and waits for the terminal `stopped` event. It is not equivalent to cancellation.
6. `cancel` closes capture first, cancels recognition, clears provisional text and unconsumed audio, and waits for the terminal `cancelled` event.
7. Stop and cancel are idempotent. The first terminal transition wins. A repeated or late command must not reopen a stream or emit a second terminal event. An unknown/stale session returns a quiet request rejection; it is not a session failure.
8. The product must not provide document content, a selection, a target identifier, or dictated text as part of the engine request. The editor target remains product-owned.

Device identifiers are opaque and may change after a device is removed, reconnected, or the application restarts. Persist the preference for **System default** where possible. If a user explicitly selected a device and it disappears, report the problem and ask the user to select again; never silently fall back to another microphone.

## 4. Version-1 event contract

All events contain `version: 1`, `sessionId`, and a monotonically increasing, session-wide `eventSequence`.

```ts
export type DictationEvent =
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "started";
      recognitionMode: "streaming" | "utterance";
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "partial";
      segmentId: string;
      revision: number;
      text: string;
      languageTag?: string;
      startMs?: number;
      endMs?: number;
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "final";
      segmentId: string;
      revision: number;
      text: string;
      languageTag?: string;
      startMs?: number;
      endMs?: number;
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "degraded";
      code: "audio-xrun" | "audio-overflow" | "input-discontinuity";
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "quality";
      issues: DictationAudioQualityIssue[];
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "stopped";
      reason: "user" | "automatic-timeout";
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "cancelled";
    }
  | {
      version: 1;
      sessionId: string;
      eventSequence: number;
      type: "failed";
      code: DictationErrorCode;
    };

export type DictationAudioQualityIssue =
  | "background-noise"
  | "no-microphone-signal"
  | "input-too-loud"
  | "input-too-quiet"
  | "speech-too-fast"
  | "speech-too-slow";

export type DictationErrorCode =
  | "permission-denied"
  | "no-input-device"
  | "device-busy"
  | "device-disappeared"
  | "unsupported-device-format"
  | "unsupported-language"
  | "model-unavailable"
  | "model-invalid"
  | "resource-limit"
  | "capture-failed"
  | "recognition-failed"
  | "worker-unresponsive"
  | "host-bridge-failed"
  | "shutdown-failed";
```

Event invariants:

- `eventSequence` strictly increases within a session. Ignore duplicates and stale events; never reorder an event stream by wall-clock receipt time.
- `segmentId` identifies one logical transcript segment and stays stable across its partial revisions and final event. `revision` increases for each replacement. The adapter must preserve this identity even when a provider's native result type exposes only a segment sequence.
- A partial replaces the previous provisional text for that segment. It is never appended as a second copy.
- A final event supersedes the provisional version of the same segment. No later update for that segment is valid.
- A final-only model emits no partial events. Do not invent interim words or call repeated offline decoding native streaming.
- Timing offsets, when present, are relative to the session audio timeline, not inference time or wall-clock time. Omit unavailable timings.
- `languageTag` is included only when supported by the admitted model/runtime pair and validated against its reviewed capabilities. Do not guess a tag or silently change the user's explicit language selection.
- Exactly one terminal event is emitted. All final events produced by a normal stop or automatic timeout precede `stopped`. `reason: "user"` identifies the user's second click; `reason: "automatic-timeout"` identifies the recognizer's terminal timeout and is normal completion, never an error. Previously finalised segments remain valid if a later segment fails.
- `degraded` is a content-free diagnostic signal only; it is not a terminal event or a user-facing error. Silence, no-match, low-confidence and ordinary phrase-end events do not emit `failed`.
- `quality` is a non-terminal current-state snapshot. It may be updated while dictation is active, including when the audio ring is empty. An empty issue list clears prior hints. Quality issues do not stop capture, change the button state, or emit `failed`.
- No-signal quality findings must come from an actual provider/analyser result; an empty transcript, an ordinary pause or no queued PCM samples alone is not proof that the microphone is muted.
- The host compares each quality snapshot with the previous snapshot and emits a `quality` event only when the issue set changes. This prevents repeated status flicker or repeated announcements on each worker batch.
- A quality issue must never activate a spoken command. Background sounds and uncertain sound classifications are not command input.
- Emit `failed` only when a genuine fault prevents the session from starting or continuing, or a host-supervised component is confirmed crashed or unresponsive. API misuse/rejected commands are request results, not session failures.
- A `failed` or `cancelled` terminal event invalidates the active provisional segment. It must not commit provisional words.

Only verified, content-free diagnostic state may accompany these events. No audio samples, phonemes, embeddings, raw recognizer output objects, or diagnostic text containing dictated words may be sent.

## 5. Product insertion contract

The product adapter owns a short-lived insertion lease for the editor location that was active when the user explicitly started dictation. It must not hand the document or its text to the engine.

Before starting:

1. Confirm that the current surface is editable and the user has a valid insertion target.
2. Confirm that the target is not read-only, deleted, closed, or in the middle of an incompatible input-method-editor (IME) composition.
3. Record a product-native stable insertion anchor and, where appropriate, the selected range. Do not rely on a stale browser DOM range or simulated keystrokes.
4. Keep the active target identity fixed for the lifetime of the session. The dictation controls may receive keyboard focus without changing the target.

Once capture has started, the invoking product window must remain visible and in the foreground. If the user minimises, hides, closes, or switches away from that product window, cancel the session and require a new explicit Start action. The expected operating-system permission dialog during the pending start sequence is not treated as a user switch-away. Do not auto-resume capture when the window becomes active again.

For transcript events:

- A product may show partial text in a separate preview, or insert it provisionally only when its editor can track an engine-owned range safely.
- When a newer partial arrives, replace the exact provisional range for that `segmentId`; do not append.
- On final, replace the provisional range exactly once and mark that segment committed.
- If the user edits the provisional range, the adapter must stop treating that text as engine-owned. It must not overwrite the user's changes when a later partial/final arrives. The safe fallback is to show the final text as a non-committing suggestion for the user to insert.
- If the editor target is deleted, becomes read-only, the document/window closes, or focus moves to a different editable target, cancel the session or require a new explicit start. Never redirect the transcript to whichever field happens to have focus later.
- Do not insert text into a different product, window, document, database record, cell, form field, task, or note.
- If a surface cannot safely support provisional replacement, use final-only insertion for that surface.

Cancellation removes only uncommitted provisional text and transient audio. Final segments already committed to the document remain; cancellation is not a destructive undo of user work. The normal product save/undo behavior remains authoritative. Brightdesk-Voice itself keeps no transcript history or audio recording.

## 6. Product surface mapping

| Product | Initial eligible surface | Product-owned target rule |
|---|---|---|
| Pages | Editable document text | Track the active text range in the current document |
| Sheets | Selected cell or formula input while editing | Bind to the active cell/formula editor; never redirect to another cell |
| Decks | Text box or speaker notes | Track the active slide and text object |
| Notes | Note title or body while editable | Track the active note and insertion position |
| Database | Focused text field in the active record/form | Track record and field identity; do not change records |
| Forms | Focused response or form-authoring text field | Track the active form and field identity |
| Lists | Item title or editable item details | Track the active list item and field |
| Planner | Task title, description, or notes | Track the task and field |
| To Do | Task title or notes | Track the task and field |
| Workspace | Focused text-entry surface | Track the active workspace object and field |

A surface is eligible only when its adapter can demonstrate reliable target tracking, replacement, cancellation, undo, and Unicode insertion. The table does not require every listed field to be supported in the first prototype.

## 7. Permission and platform behavior

Permission handling is owned by the trusted host and the native capture layer. A prompt or permission check is triggered only by the user's Start action.

- **Windows:** respect the system microphone privacy controls, including the desktop-app access setting. Do not promise a separate per-app toggle for every desktop build. Map permission denial distinctly from a missing or busy device when the host can establish the difference.
- **macOS:** package `NSMicrophoneUsageDescription` and use the platform permission request at point of use. If the app is sandboxed, include and verify the appropriate microphone entitlement in the signed target that opens the device.
- **Linux:** do not assume one universal microphone permission dialog. Validate the chosen ALSA host path and the actual distribution/package sandbox. Do not grant broad host sockets or portal access as a shortcut.
- **All platforms:** preserve OS privacy indicators; the application's own visible active state supplements rather than replaces them. Do not prompt repeatedly after denial or try another device to bypass a denial.

The renderer does not request permission by opening its own browser media stream. On macOS, Electron's `systemPreferences.askForMediaAccess("microphone")` and `getMediaAccessStatus("microphone")` are host-side tools; their behavior and packaged `Info.plist` requirements must be tested with the shipped Electron version. Windows and Linux need their own platform-specific handling.

## 8. User experience and accessibility requirements

- Each product exposes exactly one visible **Dictation** button for microphone dictation. It is a single manual on/off control: a mouse click while Off requests start; a mouse click on that same button while Listening requests stop and finalises the current utterance. Standard keyboard activation (Space/Enter) and assistive-technology activation of that same native button must perform the identical transition. Do not expose separate visible Start and Stop buttons, a second voice-command-mode switch, or a global hotkey that starts listening.
- Show clear **Off**, **Starting**, **Listening**, and **Stopping** states. Show Listening only after the trusted host confirms capture has started. Ignore repeated clicks during a pending transition. Return to Off after normal stop, cancellation, startup or runtime failure, capture failure, target loss, or application shutdown.
- The user starts listening only by deliberately activating the single Dictation button. Mouse click remains the primary interaction; the same button must also support its normal keyboard and assistive-technology activation. Do not introduce a hotword, automatic start, background listening, or a separate global microphone shortcut.
- Give the button an accessible name and state, and announce meaningful state/error changes to assistive technology. Communicate microphone activity with text and an original Brightdesk icon/status, not colour or animation alone. Do not rely on sound cues; respect reduced-motion and text-scaling settings.
- Cancellation is an internal safety/terminal path for target loss, failure, or shutdown; it is not a second normal customer-facing dictation button.
- Keep focus predictable. Do not steal focus to another application or type into whichever window becomes active.
- Do not offer an enabled or misleading dictation button where no approved model supports the selected language.
- Keep this interaction consistent across all ten products and Windows, macOS and Linux, while using the appropriate native microphone permission and device behavior on each platform.

## 9. Privacy, retention, and diagnostics

- Audio capture starts only after the user clicks the single Dictation button to turn it on. The same button click turns it off; cancellation, fatal failure, target loss, or application shutdown also ends capture.
- Audio remains transient and bounded in memory. No recording, transcript cache, dictation history, voice profile, or background upload is created by the engine.
- No audio, transcript, document content, embeddings, or voice samples are sent to Brightdesk-AI, a third-party service, or any network endpoint.
- The product saves dictated text only as part of the user's ordinary product document/record/task using that product's existing save behavior. This is not a separate engine transcript store.
- Diagnostics may include platform/backend labels, durations, counts, and stable error codes only where they do not identify dictated content. Never log raw audio, transcript text, phonemes, or embeddings.
- Model acquisition is outside this bridge. Any optional language resource must use the existing Brightdesk-controlled, explicit, signed and hash-verified resource-delivery process.

## 10. Required bridge and product tests

Before the first product adapter is accepted, test:

- Renderer cannot call arbitrary IPC channels, access CPAL/Sherpa directly, or obtain raw audio.
- Main process rejects a wrong-origin sender, wrong product/session owner, malformed payload, stale device ID, and unknown session ID.
- Starting with no eligible editor target is blocked before microphone capture.
- A second start does not replace an active session.
- A partial revision replaces the same segment; final commits once; duplicate or out-of-order events are ignored.
- User edits to provisional text are never overwritten by a later recognizer update.
- Cancel clears provisional text and buffered audio; earlier final segments remain.
- Stop drains and finalises in order before the terminal event.
- Device loss, permission denial, app shutdown, window close, window minimise/hide/switch-away, and model failure leave no active stream or stuck UI indicator; returning to the window never auto-resumes capture.
- Phrase-level end silence finalizes a completed recognition segment without incorrectly treating every phrase boundary as a completed dictation session.
- A terminal continuous-recognition timeout is treated as normal automatic completion: preserve completed segments, discard uncommitted provisional content and post-terminal queued audio, release capture, report `stopped` with reason `automatic-timeout`, and return the button to Off.
- The timeout completion path and an explicit button stop leave the session in the same safe terminal state; the same button can start a new session.
- No invented hard-coded inactivity duration or separate customer-facing timeout preference is introduced.
- Undo/redo, selection replacement, IME composition, rich-text formatting, spreadsheet formula edit, right-to-left text, combining marks, emoji, and multi-paragraph insertion behave correctly for the selected surface.
- Logs, crash context, and diagnostics contain no audio or dictated text.

The first vertical slice should use one low-risk text-entry surface selected after its product repository and editor implementation are inspected. Do not pick an app solely from its product name. Prove the command bridge, microphone-to-real-model path, target safety, and offline operation before reusing the contract in the other nine products.

## 11. Implementation sequence

1. Add shared TypeScript command/event definitions and schema validation for version 1.
2. Implement the trusted host/preload bridge with sender validation, session ownership, and event subscription cleanup.
3. Connect the host to the existing provider-neutral Rust `DictationSession` contract through an internal native binding. Map `RecognitionSessionEvent::AutomaticTimeout` to `stopped` with reason `automatic-timeout`; take `DictationSession::take_automatic_finalization()` exactly once and send only accepted final transcript segments to the owning renderer. Keep the choice of Node-API versus another supported host binding in a separate implementation review.
4. Complete CPAL and ASR dependency admission, then make the start/stop/cancel path work with a real microphone and one approved local model.
5. Select one representative product text surface and prove stable target leases, partial/final replacement, user edits, cancellation, accessibility, and offline operation.
6. Extract shared product-adapter utilities only after the first product passes. Integrate the remaining products one at a time, retaining their product-specific insertion behavior.
7. Complete platform and packaged-app acceptance for every product build that embeds the shared engine.

## 12. Sources and related Brightdesk decisions

- [Cross-platform dictation design](CROSS-PLATFORM-DICTATION-DESIGN.md)
- [Provider-neutral recognition contract](RECOGNITION-CONTRACT.md)
- [Dictation session lifecycle](DICTATION-SESSION.md)
- [CPAL 0.18.2 candidate audit](CPAL-0.18.2-CANDIDATE-AUDIT.md)
- [Sherpa-ONNX 2.0.3 candidate audit](SHERPA-ONNX-2.0.3-CANDIDATE-AUDIT.md)
- [Electron contextBridge](https://www.electronjs.org/docs/latest/api/context-bridge)
- [Electron IPC](https://www.electronjs.org/docs/latest/tutorial/ipc)
- [Electron security recommendations](https://www.electronjs.org/docs/latest/tutorial/security)
- [Electron systemPreferences microphone permissions](https://www.electronjs.org/docs/latest/api/system-preferences)
- [Apple microphone usage description](https://developer.apple.com/documentation/BundleResources/Information-Property-List/NSMicrophoneUsageDescription)
- [Windows microphone privacy settings](https://support.microsoft.com/en-us/windows/privacy/turn-on-app-permissions-for-your-microphone-in-windows)
- [Microsoft continuous dictation lifecycle and automatic timeout handling](https://learn.microsoft.com/en-us/windows/apps/design/input/enable-continuous-dictation)
- [Microsoft speech-recognition silence and babble timeout definitions](https://learn.microsoft.com/en-us/windows/apps/develop/input/set-speech-recognition-timeouts)

This contract completes the product-facing **design** task only. It does not implement Electron IPC, a Rust Node binding, a recognizer, a product adapter, or cross-platform hardware support, and it does not authorise a merge or release.
