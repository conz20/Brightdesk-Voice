# Spoken dictation commands and formatting design

**Review date:** 11 December 2026  
**Status:** design plus a deterministic, provider-neutral parser prototype in draft PR #44. It recognises only an exact allowlist of `en-AU` punctuation/structure/stop phrases when command mode is explicitly selected and confidence is calibrated. It is not connected to a production recognizer, active dictation session, product UI, or editor adapter; no spoken command is shipped.  
**Scope:** shared behavior for the ten Brightdesk products.

## 1. Purpose and boundaries

Brightdesk-Voice may provide a consistent way to dictate punctuation, structure text and request simple editing actions. This remains shared engineering infrastructure. Each product keeps its own controls, editor integration, undo history and document behavior.

Spoken commands must never turn the microphone into an unrestricted remote-control interface. Commands operate only on the insertion target created by the user's explicit dictation session. They do not open files, navigate the system, execute shell commands, send/share content, delete documents, or perform actions outside the current editable surface.

## 2. One Dictation button and one active session

Every Brightdesk product uses one customer-facing **Dictation** button as a manual on/off toggle. A mouse click is the primary action to start and stop dictation; standard keyboard activation (Space/Enter) and assistive-technology activation of that same native button must invoke the identical transition. Do not add separate Start and Stop buttons, a second Voice Commands on/off switch, or a global hotkey that starts listening.

- **Off:** no dictation session is active. Clicking the button requests start.
- **Starting:** the request has been accepted but microphone capture is not yet confirmed. Show a pending state and ignore repeated clicks.
- **Listening:** show the button as active only after capture has successfully started. Spoken input is transcribed into the product-owned insertion target.
- **Stopping:** clicking the same active button requests a normal stop, finalizes the current utterance, and shows a pending state. Ignore repeated clicks while stopping.
- **Off again:** after normal stop, recognizer-reported automatic timeout, cancellation, start/capture/recognition failure, loss of the valid product target, or application shutdown, return the same button to its off state.

### Automatic timeout — Microsoft continuous-dictation pattern

Use Microsoft's documented continuous-dictation lifecycle for automatic completion, rather than adding a separate app-owned inactivity countdown.

- Short phrase/utterance endpointing may finalize a recognized segment while the continuous dictation session remains active.
- When the continuous recognizer reports terminal `TimeoutExceeded` because the user has stopped speaking, treat it as a normal automatic dictation completion, not as a microphone or recognition error.
- Preserve completed, accepted transcript segments in order; do not commit incomplete provisional text.
- Stop/release capture, close the completed recognition session, return the same Dictation button to Off, and show a brief non-blocking automatic-timeout status.
- A new deliberate click on the same button starts a fresh session. No extra Resume button, confirmation dialog, or timeout-mode control is added.
- Do not copy phrase-endpointing defaults as a full-session timeout value. Microsoft documents those as different timeout concepts and does not specify a numeric full-session inactivity duration for the continuous-dictation completion example.
- Normalize the terminal timeout reason across Windows, macOS and Linux. If a selected local recognizer does not expose a matching terminal timeout, any adapter-level equivalent must be separately reviewed and tested; do not guess a duration and call it Microsoft's setting.

The product owns the single button's mouse, keyboard and assistive-technology activation, visual states, accessibility description, active editor target and text insertion. Brightdesk-Voice owns microphone capture, local recognition and session lifecycle. The engine never reads or edits a product document.

### Microsoft-style dictation coverage

Use Microsoft Word Dictate as the behavioural reference for the breadth and discoverability of spoken input, not as a source of copied branding or cloud dependencies. The Brightdesk design should grow towards the same familiar command families, with each product enabling only actions its editor can safely perform:

- Punctuation and structure: sentence punctuation, quotes, brackets, hyphens, ellipses, spaces, new lines and paragraphs.
- Editing: backspace, delete the previous word/phrase/utterance, undo, and other bounded edits with a clear current-target rule.
- Selection and navigation: select a word/phrase/sentence/paragraph, move by word or sentence, and move to safe structural boundaries where the product supports them.
- Formatting: bold, italic, underline, strikethrough, capitalization, alignment, styles, and supported list/indent operations.
- Symbols and special characters: locale-aware names for symbols and punctuation.
- Recognition assistance: a discoverable “what can I say?” help list, language selection, microphone selection, and an automatic-punctuation preference when the local model supports it.

This is a parity direction, not a claim that every command is implemented or available in every product. Keep the grammar local and versioned. Do not copy Microsoft labels, icons, illustrations, layout assets, or service implementation. Word's web dictation documents spoken-language and microphone selection, optional auto-punctuation, sensitive-phrase filtering, punctuation/editing/selection/formatting commands, and correction suggestions. Brightdesk equivalents must remain on-device; no dictated audio or text is sent to Microsoft or another service.

Reference: [Microsoft Word Dictate guide](https://support.microsoft.com/en-us/word/dictate-your-documents-in-word-for-the-web).

Microsoft publishes several related but different products; Brightdesk should borrow the right interaction patterns without confusing their architectures:

- **Word Dictate** is the closest in-document UX reference: one Dictate control, live listening feedback, text appearing while speaking, and punctuation/editing/selection/formatting commands. Microsoft's Word for the web documentation describes a reliable internet connection and says speech utterances are sent to Microsoft. Brightdesk must not copy that cloud recognition path.
- **Windows Voice Typing** is a separate system-level feature (for example, the Windows+H entry point) and Microsoft's current documentation says it uses online Azure Speech recognition. It is not an acceptable runtime model for Brightdesk.
- **Windows Voice Access** combines dictation with broader PC control. Microsoft documents offline operation after initial setup, automatic punctuation, special-character entry, vocabulary assistance and voice editing. Brightdesk may learn from its offline and command-discoverability design, but its commands must remain restricted to the current Brightdesk product and the user's active insertion target. It must never control other apps or the operating system.

Microsoft's Voice Access guidance says voice isolation is most effective when the user is the primary speaker with moderate noise, and that very noisy or overlapping-speaker environments can still cause recognition errors. Treat noise handling as best-effort rather than a guarantee; preserve the transcript and provide a calm visual hint when the local engine detects degraded quality. [Microsoft Voice Access noise filtering](https://support.microsoft.com/en-us/accessibility/windows/voice-access/improve-speech-recognition-with-voice-access) and [Microsoft Teams noise-suppression levels](https://support.microsoft.com/en-gb/teams/meetings/reduce-background-noise-in-microsoft-teams-meetings) are additional behaviour references.\n\nReferences: [Microsoft Word Dictate](https://support.microsoft.com/en-us/word/dictate-your-documents-in-word-for-the-web), [Windows Voice Typing](https://support.microsoft.com/en-us/accessibility/windows/use-voice-typing-to-talk-instead-of-type-on-your-pc), [Windows Voice Access dictation](https://support.microsoft.com/en-us/accessibility/windows/voice-access/dictate-text-with-voice), and [Voice Access versus Voice Typing](https://support.microsoft.com/en-us/accessibility/windows/voice-access/voice-access-frequently-asked-questions-faqs).



Spoken punctuation, formatting and the small safe command allowlist are dictation features within the active session, not a separate customer-facing mode switch. They must use deterministic locale-aware grammar, preserve ordinary dictated text when intent is ambiguous, and never execute broad or destructive application actions. If a phrase could be either ordinary speech or a command, prefer literal text or ask for confirmation.

A supported spoken “stop dictation” command may request the very same normal stop transition as clicking the active Dictation button. It must not create a second stop path, duplicate finalization, or a separate pause/resume mode. A “show commands” or “open help” phrase may open the local command-help panel. The user can always stop by clicking the same Dictation button.

Use familiar desktop dictation conventions for the active microphone indication and start/stop behavior, but create original Brightdesk labels, icons, layout and artwork. Do not copy Microsoft's branding or assets.

For automatic continuous-dictation completion, use Microsoft's documented session timeout pattern as a behavioral reference: [Enable continuous dictation](https://learn.microsoft.com/en-us/windows/apps/design/input/enable-continuous-dictation). Microsoft documents a `TimeoutExceeded` completion when the user has stopped speaking and treats it as an automatic dictation timeout; the article does not specify a numeric full-session inactivity duration.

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
| Editing | delete / delete that / insert space / undo | Apply only to the current dictated utterance or tracked insertion target |
| Capitalization | capitalize / all caps / lowercase | Apply locale-aware casing to the requested next phrase or tracked text |
| Symbols | at sign / ampersand / percentage / currency or locale-specific symbol name | Insert the intended Unicode symbol for the selected locale |
| Formatting | bold / italic / underline / strikethrough [phrase] | Apply formatting only to an exact phrase or tracked range in the current surface |
| Navigation | next / previous word, sentence, paragraph, bullet or table cell | Move the product-owned insertion caret within the active target |
| Selection | select [word / phrase / sentence / paragraph] | Select only a uniquely identified range in the active target |
| Comments | add comment [spoken text] | Available only when the current product surface supports comments; show the comment before committing if target or wording is ambiguous |

The formatter must use the active locale's spacing, quotation marks, punctuation pairing and writing direction. It must preserve Unicode, combining marks, right-to-left text, emoji and the original words. It must not translate or transliterate text. If a product surface cannot safely create a requested structure, it returns a clear unsupported-command response rather than approximating the change.

Keep the Word-like correction experience gentle: when the local recognizer supplies credible alternatives for a word, the product may underline or otherwise mark that exact word and offer replacement suggestions. Suggestions are reviewable; never silently rewrite already-finalised user text. A user may accept, reject or ignore a suggestion without restarting dictation.

Provide a local command-help panel, accessible through a spoken help phrase such as “show commands”, that lists only commands supported by the active product and current language. Show the spoken-language choice, selected microphone, and automatic-punctuation option in a small Dictation settings area. Offer automatic punctuation only when the installed offline recognizer/model has verified support for the selected language.

Add a compact microphone/voice-quality area to Dictation settings, following Microsoft's documented quality guidance without copying its implementation:

- Provide a user-invoked microphone check with a live visual input meter, mute/no-signal check, and clipping/too-quiet guidance where the active platform can measure these reliably. Do not save, replay, or transmit the test audio.
- The shared Rust Dictation session currently defaults to a local Sonora `sonora-ns` 0.3.0 noise suppressor at the Low 6 dB level for 16 kHz mono recognition. It processes 10 ms frames on the worker thread, outside the real-time microphone callback. Its internal noise estimate adapts over time, but the current implementation does not classify sound sources, bypass clean rooms, or change suppression strength dynamically.
- Treat steady noise (fans, air conditioning, traffic and machinery), sudden noises (keyboard typing, taps, knocks, door slams, bangs and dishes), other people speaking or TV/radio, wind, microphone rubbing/handling, room echo/reverberation, and combinations that change during a session as required acceptance conditions, not as already-solved cases. Compare processed and dry audio and protect clean/quiet speech before increasing suppression strength.
- Use bounded processing outside the real-time microphone callback. The current processor has one persistent setting per session; it does not switch configuration during dictation. Any future changes in strength or processing path need evidence-based hysteresis and tests that show no clipping, pumping, resets or lost word boundaries. Never invent numeric thresholds before device/model testing.
- Never use a hard noise gate that removes quiet syllables. Do not assume all non-speech sounds can be perfectly removed; where speech overlaps another speaker, preserve uncertain speech rather than aggressively deleting it. Clipping or severe distortion cannot be fully reconstructed after capture.
- Other recognition sample rates currently use the original unprocessed path; the shared session API supports explicit Off mode. Product-facing noise-filter selectors are not yet implemented. Future overrides may include System default, No filtering, multiple validated background-noise strengths and user-selected Voice Isolation only when backed by an approved offline model. No silent enrolment, remote voice profile, third-party service or runtime model download.
- Map provider quality results to calm text hints. Noise, typing, another speaker, knocks, a door closing, no-signal, too-loud/too-quiet input and speech pace are hints, not stop commands or error popups. Keep listening while the session is healthy.
- Do not make a funny beep, chime, or warning noise whenever the microphone hears background sound. Quality feedback is visual and accessible text. An optional start/stop sound cue may be offered for accessibility, but it must be off by default, the user must enable it, and the listening state must remain visible without sound.
- Provide a way to dismiss a quality hint and avoid repeating the same hint on every recognition batch. Clear it when the issue has passed.
- If the platform or model cannot tell whether a sound is speech or noise with confidence, do not guess; keep the audio unaltered and let the user review the transcript.
- Non-speech sounds such as keyboard taps, knocks, door slams, fans, music, clicks, and other environmental noises must never activate a spoken command or trigger a formatting action. A command requires recognised words matching the reviewed locale grammar and the active product's allowed actions. When uncertain, preserve speech as text or leave it for review.
- Avoid speaker-to-microphone feedback. Microsoft notes that screen-reader speech played through speakers can be picked up by voice recognition; recommend a headset or suitable microphone placement, and use local acoustic echo cancellation only where the platform provides a tested implementation. Never monitor or record system audio to make this work.

An optional sensitive-phrase filter may mask configured terms locally, but it must be a user-controlled preference, explain that it changes the inserted text, and never send words to an external filtering service. Do not enable filtering silently or alter words after the user has accepted them.


## 4. Safe editing commands

The initial allowlist should be deliberately small and limited to the current uncommitted dictation or the active insertion target:

The allowlist should grow toward the familiar Word Dictate command families, but each product adapter must explicitly advertise the subset it can safely perform. The examples below are design targets, not a claim that the parser is implemented.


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

1. A product explicitly starts one dictation session. Spoken punctuation and safe editing/formatting commands are available within that same session; there is no separate command-mode button, switch, or start action.
2. The recognizer returns a phrase, selected language tag, segment identity and provider-supported confidence metadata. Do not invent confidence values when the model does not provide them.
3. The command parser compares only against a reviewed, locale-specific grammar and an allowlisted command identifier. It does not execute arbitrary natural-language instructions.
4. A command is eligible only when the selected model supports the command language and the phrase passes a language-specific confidence threshold established by evaluation.
5. If multiple commands match, a phrase is incomplete, or a normal dictated sentence resembles a command, prefer literal text or ask the user to choose. Provide a clear literal-dictation escape phrase, such as “Type …”, for users who want to say command-like words as plain text. Never guess a destructive edit.
6. The product validates the command against the current editor state and insertion lease before acting. The product, not the speech engine, performs undo, selection and document edits.
7. A product acknowledges completion or rejection through its own accessible status message. The engine does not claim an action succeeded before the product confirms it.

The first prototype should avoid free-form command interpretation. Use explicit grammar entries and deterministic action IDs so a model cannot turn unrelated speech into arbitrary application behavior.

### No false error messages

Normal pauses, silence, speech that produces no recognised words, phrase boundaries and ambiguous command-like speech are not application errors. Keep dictation listening when the session remains healthy, and treat ambiguous speech as literal text or leave it uncommitted for review. Never display an error simply because the user is quiet or the recognizer has no text to return.

Only a confirmed operational failure, crash, or host-detected unresponsive component may produce an error state. The product should then stop safely, preserve accepted final text where possible, and show one brief, helpful message. Do not expose developer exceptions or technical diagnostics to the user. Automatic timeout is normal completion, not a failure.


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

- The single Dictation button and its Start/Stop action must be keyboard-operable and labelled for screen readers. Do not provide a separate Voice commands on/off control.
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
- Noise filtering and voice isolation run locally on transient audio only. Any optional voice-isolation profile setup must be explicit, explain what is processed, retain no raw voice recording, and use only a reviewed Brightdesk-controlled offline model resource.
- The engine returns a typed, allowlisted command proposal. The product checks session ownership, current target, current selection and product capability before applying it.
- Commands that could remove user-authored content require an undoable operation and, where the effect is more than a single recent dictated segment, a visible confirmation.

## 9. Required tests before enabling a command

- A command phrase is interpreted only inside an explicitly started Dictation session; there is no separate command-mode switch. When dictation is Off, the microphone is not listening and no spoken command can run.
- A normal sentence containing a command-like word is not accidentally treated as an action.
- Every command has positive, negative, incomplete, ambiguous, noisy-audio and accent-variation cases for each enabled locale.
- Punctuation, quote pairing, spaces, paragraph boundaries and right-to-left cursor placement are correct.
- Commands cannot cross the active session, application, document, record, cell, form, task or insertion target.
- User edits invalidate stale provisional ranges; late partials cannot overwrite user text.
- Undo/redo affects only the intended dictation operation.
- Spoken-command handling ends with the Dictation session on normal stop, automatic timeout, cancel, failure, target loss and application shutdown.
- Offline operation, privacy behavior, keyboard access and screen-reader status announcements are verified.

## 10. Delivery status

This document defines a safe direction only. The spoken-command grammar, parser, locale catalogues, event/API extension, native bridge, product adapters and acceptance tests remain unimplemented. Do not advertise voice commands as available until the relevant implementation and per-locale tests pass.
