"use strict";

const { validateDictationEvent, MAX_TRANSCRIPT_SEGMENTS } = require("./index.cjs");

const LEASE_METHODS = [
  "isValid",
  "insertProvisional",
  "replaceProvisional",
  "commitProvisional",
  "insertFinal",
  "rollbackProvisional",
  "close"
];

function safeReason(value) {
  return typeof value === "string" && /^[a-z0-9-]{1,64}$/u.test(value)
    ? value
    : "target-error";
}

/**
 * Product-owned, editor-target-pinned transcript insertion controller.
 *
 * The lease methods receive only transcript segments and opaque segment
 * revisions. This object never receives a document body, DOM node, editor
 * selection, database record, cell value or task content.
 */
class TranscriptInsertionSession {
  #sessionId;
  #lease;
  #onDegraded;
  #segments = new Map();
  #lastSequence = 0;
  #started = false;
  #closed = false;
  #closeReason = null;

  constructor({ sessionId, lease, onDegraded = () => {} }) {
    if (typeof sessionId !== "string" || sessionId.length === 0 ||
        sessionId.length > 128 || /[\u0000-\u001f\u007f]/u.test(sessionId)) {
      throw new TypeError("sessionId is invalid");
    }
    if (lease === null || typeof lease !== "object" ||
        LEASE_METHODS.some((name) => typeof lease[name] !== "function")) {
      throw new TypeError("a complete product-owned insertion lease is required");
    }
    if (typeof onDegraded !== "function") throw new TypeError("onDegraded must be a function");
    this.#sessionId = sessionId;
    this.#lease = lease;
    this.#onDegraded = onDegraded;
  }

  get isClosed() { return this.#closed; }
  get closeReason() { return this.#closeReason; }
  get lastSequence() { return this.#lastSequence; }

  #validTarget() {
    try { return this.#lease.isValid() === true; }
    catch { return false; }
  }

  #rollbackPending() {
    for (const [segmentId, segment] of this.#segments) {
      if (!segment.final) {
        try {
          this.#lease.rollbackProvisional({
            segmentId,
            revision: segment.revision
          });
        } catch { /* editor may already have been destroyed */ }
      }
    }
  }

  #close(reason, rollbackPending) {
    if (this.#closed) return;
    if (rollbackPending) this.#rollbackPending();
    this.#closed = true;
    this.#closeReason = safeReason(reason);
    try { this.#lease.close({ reason: this.#closeReason }); }
    catch { /* the product target is already unavailable */ }
  }

  #abort(reason) {
    this.#close(reason, true);
    return { accepted: false, reason: this.#closeReason };
  }

  #commitOutstanding() {
    for (const [segmentId, segment] of this.#segments) {
      if (segment.final) continue;
      this.#lease.commitProvisional({ segmentId, revision: segment.revision });
      this.#segments.set(segmentId, { revision: segment.revision, final: true });
    }
  }

  /**
   * Apply one validated host event to this fixed editor target.
   * Returns a small status object; it never returns transcript or document data.
   */
  apply(event) {
    if (this.#closed) return { accepted: false, reason: "session-closed" };
    const errors = validateDictationEvent(event);
    if (errors.length) return { accepted: false, reason: "invalid-event" };
    if (event.sessionId !== this.#sessionId) return { accepted: false, reason: "wrong-session" };
    if (event.eventSequence <= this.#lastSequence) return { accepted: false, reason: "stale-event" };

    if (event.type === "started") {
      if (this.#started || this.#lastSequence !== 0) return { accepted: false, reason: "duplicate-start" };
      if (!this.#validTarget()) return this.#abort("target-invalid");
      this.#started = true;
      this.#lastSequence = event.eventSequence;
      return { accepted: true, reason: "started" };
    }

    if (event.type === "failed" || event.type === "cancelled") {
      this.#lastSequence = event.eventSequence;
      this.#close(event.type, true);
      return { accepted: true, reason: event.type };
    }

    if (!this.#started) return { accepted: false, reason: "not-started" };
    if (!this.#validTarget()) return this.#abort("target-invalid");

    if (event.type === "partial" || event.type === "final") {
      const previous = this.#segments.get(event.segmentId);
      if (!previous && this.#segments.size >= MAX_TRANSCRIPT_SEGMENTS) return this.#abort("segment-limit");
      if (previous?.final) return { accepted: false, reason: "segment-final" };
      if (previous && event.revision <= previous.revision) {
        return { accepted: false, reason: "stale-revision" };
      }

      try {
        if (event.type === "partial") {
          if (previous) {
            this.#lease.replaceProvisional({
              segmentId: event.segmentId,
              previousRevision: previous.revision,
              revision: event.revision,
              text: event.text
            });
          } else {
            this.#lease.insertProvisional({
              segmentId: event.segmentId,
              revision: event.revision,
              text: event.text
            });
          }
          this.#segments.set(event.segmentId, { revision: event.revision, final: false });
        } else {
          if (previous) {
            this.#lease.commitProvisional({
              segmentId: event.segmentId,
              revision: event.revision,
              text: event.text
            });
          } else {
            this.#lease.insertFinal({
              segmentId: event.segmentId,
              revision: event.revision,
              text: event.text
            });
          }
          this.#segments.set(event.segmentId, { revision: event.revision, final: true });
        }
      } catch {
        return this.#abort("insertion-failed");
      }
      this.#lastSequence = event.eventSequence;
      return { accepted: true, reason: event.type };
    }

    if (event.type === "degraded") {
      this.#lastSequence = event.eventSequence;
      try { this.#onDegraded(event.code); }
      catch { return this.#abort("target-error"); }
      return { accepted: true, reason: "degraded" };
    }

    if (event.type === "stopped") {
      try { this.#commitOutstanding(); }
      catch { return this.#abort("insertion-failed"); }
      this.#lastSequence = event.eventSequence;
      this.#close("stopped", false);
      return { accepted: true, reason: "stopped" };
    }

    return { accepted: false, reason: "unsupported-event" };
  }

  /** Cancel/dispose this editor lease and remove any uncommitted partial text. */
  cancel(reason = "cancelled") {
    this.#close(reason, true);
  }
}

module.exports = { TranscriptInsertionSession };
