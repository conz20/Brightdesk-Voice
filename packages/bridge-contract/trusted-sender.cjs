"use strict";

/**
 * True only for IPC sent by the top-level frame of a live page.
 *
 * Electron's WebFrameMain has no `isMainFrame` property. The top frame is the
 * one whose `parent` is null. `senderFrame` is null once the frame has been
 * destroyed or has navigated away, so that case is refused too.
 */
function isMainFrameEvent(event) {
  const frame = event?.senderFrame;
  return Boolean(frame) && frame.parent === null && frame.detached !== true;
}

module.exports = { isMainFrameEvent };
