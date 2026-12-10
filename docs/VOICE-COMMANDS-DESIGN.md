# Spoken dictation commands and formatting design

**Review date:** 10 December 2026  
**Status:** proposed design only; no spoken-command parser or product command adapter is implemented.  
**Scope:** shared behavior for the ten Brightdesk products.

## 1. Purpose and boundaries

Brightdesk-Voice may provide a consistent way to dictate punctuation, structure text and request simple editing actions. This remains shared engineering infrastructure. Each product keeps its own controls, editor integration, undo history and document behavior.

Spoken commands must never turn the microphone into an unrestricted remote-control interface. Commands operate only on the insertion target created by the user's explicit dictation session. They do not open files, navigate the system, execute shell commands, send/share content, delete documents, or perform actions outside the current editable surface.

## 2. One Dictation button and one active session

Every Brightdesk product uses one customer-facing **Dictation** button as a manual on/off toggle. The user clicks the same button with the mouse to start and stop dictation. Do not add separate Start and Stop buttons or a second Voice Commands on/off switch.

- **Off:** no dictation session is active. Clicking the button requests start.
- **Starting:** the request has been accepted but microphone capture is not yet confirmed. Show a pending state and ignore repeated clicks.
- **Listening:** show the button as active only after capture has successfully started. Spoken input is transcribed into the product-owned insertion target.
- **Stopping:** clicking the same active button requests a normal stop, finalizes the current utterance, and shows a pending state. Ignore repeated clicks while stopping.
- **Off again:** after normal stop, cancellation, start/capture/recognition failure, loss of the valid product target, application shutdown, or a configured prolonged-inactivity timeout, return the same button to its off state.

### Prolonged-inactivity auto-stop

- A short pause while the user thinks or between sentences may finalize a speech segment, but must leave the dictation session and microphone active.
- A separate, generous inactivity timer may end the full session only after prolonged silence. New detected speech resets the timer; active speech must never be cut off by a fixed maximum session duration.
- On expiry, safely finalize completed pending transcript text, stop/release the microphone, show the Dictation button as Off, and provide a brief non-blocking inactivity status.
- The same button starts a fresh session on the next deliberate click. Do not introduce a resume button, confirmation dialog, or additional in-session control.
- Expose the timeout as a product preference with a generous default and an option to disable it. Keep this timeout distinct from the recognition engine's short end-of-utterance silence handling.

The product owns the button's mouse interaction, visual states, accessibility description, active editor target and text insertion. Brightdesk-Voice owns microphone capture, local recognition and session lifecycle. The engine never reads or edits a product document.

Spoken punctuation, formatting and the small safe command allowlist are dictation features within the active session, not a separate customer-facing mode switch. They must use deterministic locale-aware grammar, preserve ordinary dictated text when intent is ambiguous, and never execute broad or destructive application actions. If a phrase could be either ordinary speech or a command, prefer literal text or ask for confirmation.

Use familiar desktop dictation conventions for the active microphone indication and start/stop behavior, but create original Brightdesk labels, icons, layout and artwork. Do not copy Microsoft's branding or assets.

## 3. Formatting commands

Formatting commands insert text or structural markers into the current insertion target. The following are examples of English command labels, not the only supported phrases or a claim of current functionality.

| Intent | Example command | Expected effect |
|---|---|---|
| Punctuation | comma | Insert the locale's comma character |
| Punctuation | full stop / period | Insert the locale's sentence-ending punctuation |
| Punctuation | question mark | Insert the locale's question mark |
| Punctuation | exclamation mark | Insert the locale's exclamation mark |
| Punctuation | colon / semicolon | Insert the locale's punctuation |
| Quotes | open quote / close quote | Insert the locale's paired quotation marks and update quote state |
| Brackets | open parenthesis / close parenthesis | Insert paired brackets and update cursor placement |
| Structure | new line | Insert a line break |
| Structure | new paragraph | Insert a paragraph boundary |
| Structure | start bullets / end bullets | Start or finish a product-supported list |

The formatter must use the active locale's spacing, quotation marks, punctuation pairing and writing direction. It must preserve Unicode, combining marks, right-to-left text, emoji and the original words. It must not translate or transliterate text. If a product surface cannot safely create a requested structure, it returns a clear unsupported-command response rather than approximating the change.

## 4. Safe editing commands

The initial allowlist should be deliberately small and limited to the current uncommitted dictation or the active insertion target:

- **Undo last dictated segment** — revert only the most recent dictation operation owned by the current session.
- **Redo last dictated segment** — redo only that same reversible operation when no later user edit has invalidated it.
- **Delete previous word** — remove one word immediately before the current insertion cursor.
- **Delete previous sentence** — remove the sentence immediately before the cursor, with a confirmation preview where sentence boundaries are uncertain.
- **Delete previous paragraph** — remove only the current paragraph created in the active target, and require confirmation before committing.
- **Select previous sentence** — request a product-owned selection of the sentence immediately before the cursor.
- **Replace selected text with …** — only when the product has an exact tracked selection; if matching is ambiguous or the user has edited the provisional range, show a preview and ask for confirmation.

Do not include broad or destructive commands such as "clear everything", "delete the document", "delete the record", "send", "share", "publish", "submit", "buy", "run", or "open". Those actions are outside the dictation engine's authority.

A command is never allowed to change the active product, document, record, cell, form, task or insertion target. If the target becomes invalid, stop command handling and cancel dictation safely.

## 5. Recognition and ambiguity rules

1. A product explicitly starts a dictation session; command mode is a separate explicit choice.
2. The recognizer returns a phrase, selected language tag, segment identity and provider-supported confidence metadata. Do not invent confidence values when the model does not provide them.
3. The command parser compares only against a reviewed, locale-specific grammar and an allowlisted command identifier. It does not execute arbitrary natural-language instructions.
4. A command is eligible only when the selected model supports the command language and the phrase passes a language-specific confidence threshold established by evaluation.
5. If multiple commands match, a phrase is incomplete, or a normal dictated sentence resembles a command, prefer literal text or ask the user to choose. Never guess a destructive edit.
6. The product validates the command against the current editor state and insertion lease before acting. The product, not the speech engine, performs undo, selection and document edits.
7. A product acknowledges completion or rejection through its own accessible status message. The engine does not claim an action succeeded before the product confirms it.

The first prototype should avoid free-form command interpretation. Use explicit grammar entries and deterministic action IDs so a model cannot turn unrelated speech into arbitrary application behavior.

## 6. Product integration responsibilities

| Product | Initial command context | Product responsibility |
|---|---|---|
| Pages | Current document text range | Apply punctuation, paragraph/list structure, tracked undo and safe replacement in the active document |
| Sheets | Active cell editor or formula input | Preserve formulas and cell identity; do not change selection or execute formulas as commands |
| Decks | Active text box or speaker-notes editor | Keep the active slide and text object fixed |
| Notes | Current note title or body | Keep the note and insertion position fixed |
| Database | Focused text field in the active record | Keep record and field identity fixed; never submit/delete a record by voice command |
| Forms | Focused response or authoring text field | Keep the form and field identity fixed; never submit a form by command |
| Lists | Current item title or details field | Keep the list item fixed; do not complete or delete unrelated items |
| Planner | Active task title, description or notes | Keep the task and field fixed; do not create, assign or schedule other tasks by voice |
| To Do | Active task title or notes | Keep the task fixed; do not complete or delete unrelated tasks |
| Workspace | Current editable workspace object | Use only the active object's product-owned text adapter |

A product may support fewer commands on a given surface. A capability must be declared by that adapter and tested; the presence of a shared command grammar does not make every editor capable of safely applying every action.

## 7. Accessibility and user control

- Start, Stop, Cancel and Voice commands on/off must be keyboard-operable and labelled for screen readers.
- State is conveyed by text and an icon, not colour or sound alone.
- The active microphone state remains visible while capture is running.
- Provide a clear way to review, undo and correct the last dictated segment.
- Never move focus to another application or type into whichever window becomes active.
- Do not rely on audio cues to indicate listening; keep visual and assistive-technology feedback available.
- Respect system text scaling, reduced motion and the selected language's reading direction.

## 8. Privacy, offline operation and security

- Command matching and execution decisions stay on-device.
- No cloud inference, remote speech API, telemetry, analytics, audio upload or transcript upload.
- No recording or command-history persistence by default.
- Do not log recognized phrases, command text, selected text or document content. Diagnostics may contain only allowlisted command IDs, content-free outcome codes and timing where necessary.
- Command grammars and language resources are versioned Brightdesk-controlled resources and must work offline once installed.
- The engine returns a typed, allowlisted command proposal. The product checks session ownership, current target, current selection and product capability before applying it.
- Commands that could remove user-authored content require an undoable operation and, where the effect is more than a single recent dictated segment, a visible confirmation.

## 9. Required tests before enabling a command

- A command phrase is not executed while command mode is off; its words remain ordinary dictated text.
- A normal sentence containing a command-like word is not accidentally treated as an action.
- Every command has positive, negative, incomplete, ambiguous, noisy-audio and accent-variation cases for each enabled locale.
- Punctuation, quote pairing, spaces, paragraph boundaries and right-to-left cursor placement are correct.
- Commands cannot cross the active session, application, document, record, cell, form, task or insertion target.
- User edits invalidate stale provisional ranges; late partials cannot overwrite user text.
- Undo/redo affects only the intended dictation operation.
- Command mode ends on stop, cancel, failure, target loss and application shutdown.
- Offline operation, privacy behavior, keyboard access and screen-reader status announcements are verified.

## 10. Delivery status

This document defines a safe direction only. The spoken-command grammar, parser, locale catalogues, event/API extension, native bridge, product adapters and acceptance tests remain unimplemented. Do not advertise voice commands as available until the relevant implementation and per-locale tests pass.
