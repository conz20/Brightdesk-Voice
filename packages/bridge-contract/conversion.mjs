const MAX_SESSION_ID_LENGTH = 128;
const MAX_MODEL_ID_LENGTH = 128;
const MAX_DEVICE_ID_LENGTH = 256;
const MAX_DEVICE_LABEL_LENGTH = 160;
const MIN_SAMPLE_RATE_HZ = 8_000;
const MAX_SAMPLE_RATE_HZ = 192_000;
const MAX_CHANNELS = 2;
const MAX_METRIC_FRAMES = 10_000_000;

const DEGRADED_CODES = new Set([
  "audio-xrun",
  "input-discontinuity",
  "output-underrun",
  "output-discontinuity"
]);

const ERROR_CODES = new Set([
  "permission-denied",
  "no-input-device",
  "no-output-device",
  "device-busy",
  "device-disappeared",
  "unsupported-device-format",
  "model-unavailable",
  "model-invalid",
  "resource-limit",
  "session-already-active",
  "invalid-session",
  "capture-failed",
  "conversion-failed",
  "render-failed",
  "shutdown-failed",
  "consent-required"
]);

function isRecord(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

function hasExactKeys(value, required, optional = []) {
  if (!isRecord(value)) return false;
  const allowed = new Set([...required, ...optional]);
  return required.every((key) => Object.hasOwn(value, key)) &&
    Object.keys(value).every((key) => allowed.has(key));
}

function isOpaqueId(value, maximum = MAX_SESSION_ID_LENGTH) {
  return typeof value === "string" && value.length > 0 &&
    value.length <= maximum &&
    !/[\u0000-\u001f\u007f/\\]/u.test(value);
}

function validateDeviceChoice(value, name, errors) {
  if (!isRecord(value)) {
    errors.push(name + " must be a device-choice object");
    return;
  }
  if (value.kind === "system-default") {
    if (!hasExactKeys(value, ["kind"])) {
      errors.push(name + " system-default choice has unexpected fields");
    }
  } else if (value.kind === "explicit") {
    if (!hasExactKeys(value, ["kind", "deviceId"]) ||
        !isOpaqueId(value.deviceId, MAX_DEVICE_ID_LENGTH)) {
      errors.push(name + " explicit choice requires a valid deviceId");
    }
  } else {
    errors.push(name + ".kind must be system-default or explicit");
  }
}

function validateAudioFormat(value, name, errors) {
  if (!hasExactKeys(value, ["sampleRateHz", "channelCount"])) {
    errors.push(name + " must contain exactly sampleRateHz and channelCount");
    return;
  }
  if (!Number.isSafeInteger(value.sampleRateHz) ||
      value.sampleRateHz < MIN_SAMPLE_RATE_HZ ||
      value.sampleRateHz > MAX_SAMPLE_RATE_HZ) {
    errors.push(name + ".sampleRateHz is outside the supported range");
  }
  if (!Number.isSafeInteger(value.channelCount) ||
      value.channelCount < 1 || value.channelCount > MAX_CHANNELS) {
    errors.push(name + ".channelCount is outside the supported range");
  }
}

/** Validate the renderer-to-main conversion request. It accepts opaque local IDs only. */
export function validateVoiceConversionStartRequest(request, { approvedModelIds } = {}) {
  const errors = [];
  const keys = ["modelId", "inputDevice", "outputDevice", "inputFormat", "outputFormat"];
  if (!hasExactKeys(request, keys)) {
    return ["request must contain exactly modelId, inputDevice, outputDevice, inputFormat and outputFormat"];
  }

  if (!isOpaqueId(request.modelId, MAX_MODEL_ID_LENGTH)) {
    errors.push("modelId must be an opaque local model identifier");
  } else if (!(approvedModelIds instanceof Set) || !approvedModelIds.has(request.modelId)) {
    errors.push("modelId is not locally approved");
  }

  validateDeviceChoice(request.inputDevice, "inputDevice", errors);
  validateDeviceChoice(request.outputDevice, "outputDevice", errors);
  validateAudioFormat(request.inputFormat, "inputFormat", errors);
  validateAudioFormat(request.outputFormat, "outputFormat", errors);
  return errors;
}

/** Validate one content-free conversion lifecycle/metrics event. */
export function validateVoiceConversionEvent(event) {
  if (!isRecord(event)) return ["event must be a plain object"];
  const common = ["version", "sessionId", "eventSequence", "type"];
  if (event.version !== 1) return ["event.version must be 1"];
  if (!isOpaqueId(event.sessionId)) return ["event.sessionId is invalid"];
  if (!Number.isSafeInteger(event.eventSequence) || event.eventSequence < 1) {
    return ["event.eventSequence must be a positive safe integer"];
  }

  const errors = [];
  let required = common;
  if (event.type === "started" || event.type === "stopped" || event.type === "cancelled") {
    // Lifecycle events carry no unrecognised payload.
  } else if (event.type === "metrics") {
    required = [...common, "inputFrames", "outputFrames", "processingMicros"];
    for (const key of ["inputFrames", "outputFrames", "processingMicros"]) {
      if (!Number.isSafeInteger(event[key]) || event[key] < 0 ||
          event[key] > MAX_METRIC_FRAMES) {
        errors.push("metrics." + key + " is invalid");
      }
    }
    if (Object.hasOwn(event, "latencyMicros") &&
        (!Number.isSafeInteger(event.latencyMicros) || event.latencyMicros < 0 ||
          event.latencyMicros > MAX_METRIC_FRAMES)) {
      errors.push("metrics.latencyMicros is invalid");
    }
    return validateExactEventKeys(event, [...required], ["latencyMicros"], errors);
  } else if (event.type === "degraded") {
    required = [...common, "code"];
    if (!DEGRADED_CODES.has(event.code)) errors.push("degraded.code is invalid");
  } else if (event.type === "failed") {
    required = [...common, "code"];
    if (!ERROR_CODES.has(event.code)) errors.push("failed.code is invalid");
  } else {
    return ["event.type is not part of voice-conversion V1"];
  }
  return validateExactEventKeys(event, required, [], errors);
}

function validateExactEventKeys(event, required, optional, errors) {
  if (!hasExactKeys(event, required, optional)) {
    errors.push("event contains missing or unexpected fields");
  }
  return errors;
}

/**
 * Stateful validator for one conversion session's ordered event stream.
 * It retains only lifecycle metadata and counts; it never accepts or stores PCM.
 */
export class VoiceConversionEventStream {
  #sessionId;
  #lastSequence = 0;
  #started = false;
  #terminal = false;

  constructor(sessionId) {
    if (!isOpaqueId(sessionId)) throw new TypeError("sessionId is invalid");
    this.#sessionId = sessionId;
  }

  accept(event) {
    const errors = validateVoiceConversionEvent(event);
    if (errors.length) return { accepted: false, errors };
    if (event.sessionId !== this.#sessionId) {
      return { accepted: false, errors: ["event belongs to another conversion session"] };
    }
    if (this.#terminal) {
      return { accepted: false, errors: ["conversion session already has a terminal event"] };
    }
    if (event.eventSequence <= this.#lastSequence) {
      return { accepted: false, errors: ["eventSequence must increase monotonically"] };
    }

    if (event.type === "started") {
      if (this.#started || this.#lastSequence !== 0) {
        return { accepted: false, errors: ["started must be the first and only start event"] };
      }
      this.#started = true;
    } else if (event.type === "metrics" || event.type === "degraded" ||
               event.type === "stopped" || event.type === "cancelled") {
      if (!this.#started) {
        return { accepted: false, errors: ["conversion event arrived before started"] };
      }
    }

    this.#lastSequence = event.eventSequence;
    if (["stopped", "cancelled", "failed"].includes(event.type)) this.#terminal = true;
    return { accepted: true, errors: [] };
  }

  get isStarted() {
    return this.#started;
  }

  get isTerminal() {
    return this.#terminal;
  }

  get lastSequence() {
    return this.#lastSequence;
  }
}

export const VOICE_CONVERSION_ERROR_CODES = Object.freeze([...ERROR_CODES]);
