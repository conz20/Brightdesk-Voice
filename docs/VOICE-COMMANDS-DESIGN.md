# Spoken dictation commands and formatting design

**Review date:** 10 December 2026  
**Status:** proposed design only; no spoken-command parser or product command adapter is implemented.  
**Scope:** shared behavior for the ten Brightdesk products.

## 1. Purpose and boundaries

Brightdesk-Voice may provide a consistent way to dictate punctuation, structure text and request simple editing actions. This remains shared engineering infrastructure. Each product keeps its own controls, editor integration, undo history and document behavior.

Spoken commands must never turn the microphone into an unrestricted remote-control interface. Commands operate only on the insertion target created by the user's explicit dictation session. They do not open files, navigate the system, execute shell commands, send/share content, delete documents, or perform actions outside the current editable surface.

## 2. Two explicit modes

### Dictation mode — the default

- Spoken words are treated as text.
- The admitted speech model may return ordinary punctuation as part of its transcript.
- Words such as "comma", "period", "delete that" or "new paragraph" are inserted as spoken words unless the product's explicit command mode is active.
- Language-specific punctuation produced by the recognizer is preserved; Brightdesk must not apply English punctuation rules to every language.
- Start and stop remain visible product controls. No always-on microphone, hotword listener or global microphone shortcut is introduced.

### Voice-command mode — user enabled

- The product shows a clear, accessible **Voice commands on** state and offers an obvious way to turn it off.
- The user enables it from the dictation control or a product-owned control while a valid insertion target is active.
- The engine uses only the command grammar for the selected spoken language/locale. The UI language or operating-system display language is not treated as proof of the spoken language.
- Command mode is limited to the active dictation session and automatically ends when the session stops, is cancelled, fails, or loses its valid product target.
- When command recognition is uncertain, the phrase is returned as ordinary transcript text or shown for confirmation. It must not silently perform an action.

The first implementation should support a small, high-confidence allowlist. Do not ship command mode until each supported locale has tested command phrases, common homophones, accent variation, noise behavior and a reliable literal-dictation fallback.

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
