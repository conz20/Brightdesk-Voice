const ERROR_CODES = new Set([
  "permission-denied", "no-input-device", "device-busy", "device-disappeared",
  "unsupported-device-format", "unsupported-language", "model-unavailable",
  "model-invalid", "resource-limit", "session-already-active", "invalid-session",
  "capture-failed", "recognition-failed", "shutdown-failed"
]);
const DEGRADATION_CODES = new Set(["audio-xrun", "audio-overflow", "input-discontinuity"]);
const RECOGNITION_MODES = new Set(["streaming", "utterance"]);
const MAX_SESSION_ID_LENGTH = 128;
const MAX_SEGMENT_ID_LENGTH = 128;
const MAX_TRANSCRIPT_LENGTH = 16_384;
export const MAX_TRANSCRIPT_SEGMENTS = 4096;

function isRecord(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

function hasExactKeys(value, required, optional = []) {
  const allowed = new Set([...required, ...optional]);
  return required.every((key) => Object.hasOwn(value, key)) &&
    Object.keys(value).every((key) => allowed.has(key));
}

function isOpaqueId(value, maximum = MAX_SESSION_ID_LENGTH) {
  return typeof value === "string" && value.length > 0 &&
    value.length <= maximum && !/[\u0000-\u001f\u007f]/u.test(value);
}

function canonicalLanguageTag(value) {
  if (typeof value !== "string" || value.length === 0 || value.length > 255) return null;
  try {
    return Intl.getCanonicalLocales(value)[0] ?? null;
  } catch {
    return null;
  }
}

function validTimeFields(event) {
  for (const key of ["startMs", "endMs"]) {
    if (Object.hasOwn(event, key) &&
        (!Number.isSafeInteger(event[key]) || event[key] < 0)) return false;
  }
  return !Object.hasOwn(event, "startMs") || !Object.hasOwn(event, "endMs") ||
    event.endMs >= event.startMs;
}

/** Validate a product-to-host V1 start request. */
export function validateDictationStartRequest(request, { approvedLanguageTags } = {}) {
  const errors = [];
  if (!isRecord(request) || !hasExactKeys(request, ["languageTag", "device"])) {
    return ["request must contain exactly languageTag and device"];
  }

  const canonical = canonicalLanguageTag(request.languageTag);
  if (!canonical) errors.push("languageTag must be a structurally valid BCP 47 tag");
  if (approvedLanguageTags !== undefined) {
    if (!(approvedLanguageTags instanceof Set) ||
        !canonical || !approvedLanguageTags.has(canonical)) {
      errors.push("languageTag is not in the locally approved language set");
    }
  }

  const device = request.device;
  if (!isRecord(device)) {
    errors.push("device must be a device-choice object");
  } else if (device.kind === "system-default") {
    if (!hasExactKeys(device, ["kind"])) errors.push("system-default device choice has unexpected fields");
  } else if (device.kind === "explicit") {
    if (!hasExactKeys(device, ["kind", "deviceId"]) || !isOpaqueId(device.deviceId, 256)) {
      errors.push("explicit device choice requires a valid opaque deviceId");
    }
  } else {
    errors.push("device.kind must be system-default or explicit");
  }
  return errors;
}

/** Validate an untrusted host-to-renderer V1 event without mutating it. */
export function validateDictationEvent(event) {
  if (!isRecord(event)) return ["event must be a plain object"];
  const common = ["version", "sessionId", "eventSequence", "type"];
  if (event.version !== 1) return ["event.version must be 1"];
  if (!isOpaqueId(event.sessionId)) return ["event.sessionId is invalid"];
  if (!Number.isSafeInteger(event.eventSequence) || event.eventSequence < 1) {
    return ["event.eventSequence must be a positive safe integer"];
  }

  const errors = [];
  const type = event.type;
  let required = common;
  let optional = [];

  if (type === "started") {
    required = [...common, "recognitionMode"];
    if (!RECOGNITION_MODES.has(event.recognitionMode)) errors.push("started.recognitionMode is invalid");
  } else if (type === "partial" || type === "final") {
    required = [...common, "segmentId", "revision", "text"];
    optional = ["languageTag", "startMs", "endMs"];
    if (!isOpaqueId(event.segmentId, MAX_SEGMENT_ID_LENGTH)) errors.push(type + ".segmentId is invalid");
    if (!Number.isSafeInteger(event.revision) || event.revision < 1) errors.push(type + ".revision must be a positive safe integer");
    if (typeof event.text !== "string" || event.text.length > MAX_TRANSCRIPT_LENGTH) errors.push(type + ".text is invalid or too long");
    if (Object.hasOwn(event, "languageTag") && !canonicalLanguageTag(event.languageTag)) errors.push(type + ".languageTag is invalid");
    if (!validTimeFields(event)) errors.push(type + " timing fields are invalid");
  } else if (type === "degraded") {
    required = [...common, "code"];
    if (!DEGRADATION_CODES.has(event.code)) errors.push("degraded.code is invalid");
  } else if (type === "stopped" || type === "cancelled") {
    // Terminal events carry no additional payload.
  } else if (type === "failed") {
    required = [...common, "code"];
    if (!ERROR_CODES.has(event.code)) errors.push("failed.code is invalid");
  } else {
    return ["event.type is not part of V1"];
  }

  if (!hasExactKeys(event, required, optional)) errors.push("event contains missing or unexpected fields");
  return errors;
}

/**
 * Stateful, in-memory validator for one session's ordered event stream.
 * It retains only segment IDs/revisions and lifecycle metadata, never audio.
 */
export class DictationEventStream {
  #sessionId;
  #lastSequence = 0;
  #started = false;
  #terminal = false;
  #segments = new Map();

  constructor(sessionId) {
    if (!isOpaqueId(sessionId)) throw new TypeError("sessionId is invalid");
    this.#sessionId = sessionId;
  }

  accept(event) {
    const errors = validateDictationEvent(event);
    if (errors.length) return { accepted: false, errors };
    if (event.sessionId !== this.#sessionId) return { accepted: false, errors: ["event belongs to another session"] };
    if (this.#terminal) return { accepted: false, errors: ["session already has a terminal event"] };
    if (event.eventSequence <= this.#lastSequence) {
      return { accepted: false, errors: ["eventSequence must increase monotonically"] };
    }

    if (event.type === "started") {
      if (this.#started || this.#lastSequence !== 0) return { accepted: false, errors: ["started must be the first and only start event"] };
    } else if (event.type === "partial" || event.type === "final") {
      if (!this.#started) return { accepted: false, errors: ["transcript event arrived before started"] };
      const previous = this.#segments.get(event.segmentId);
      if (previous?.final) return { accepted: false, errors: ["a finalised segment cannot be revised"] };
      if (!previous && this.#segments.size >= MAX_TRANSCRIPT_SEGMENTS) {
        return { accepted: false, errors: ["transcript segment limit exceeded"] };
      }
      if (previous && event.revision <= previous.revision) {
        return { accepted: false, errors: ["segment revision must increase"] };
      }
      this.#segments.set(event.segmentId, { revision: event.revision, final: event.type === "final" });
    } else if ((event.type === "degraded" || event.type === "stopped") && !this.#started) {
      return { accepted: false, errors: [event.type + " event arrived before started"] };
    }

    this.#lastSequence = event.eventSequence;
    if (event.type === "started") this.#started = true;
    if (["stopped", "cancelled", "failed"].includes(event.type)) this.#terminal = true;
    return { accepted: true, errors: [] };
  }

  get isTerminal() { return this.#terminal; }
  get lastSequence() { return this.#lastSequence; }
}
