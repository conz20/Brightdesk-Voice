import { randomUUID } from "node:crypto";
import {
  DictationEventStream,
  validateDictationEvent,
  validateDictationStartRequest
} from "./index.mjs";

const PROVIDER_EVENT_TYPES = new Set(["partial", "final", "degraded"]);
const MAX_PENDING_EVENTS = 64;
const MAX_SESSIONS = 10;

function isRecord(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}

function isOwnerKey(value) {
  return (typeof value === "object" && value !== null) || typeof value === "function";
}

function isValidSessionId(value) {
  return typeof value === "string" && value.length > 0 && value.length <= 128 &&
    !/[\u0000-\u001f\u007f]/u.test(value);
}

function isApprovedLanguageSet(value) {
  if (!(value instanceof Set) || value.size === 0) return false;
  for (const tag of value) {
    if (typeof tag !== "string") return false;
    try {
      if (Intl.getCanonicalLocales(tag)[0] !== tag) return false;
    } catch {
      return false;
    }
  }
  return true;
}

function snapshotStartRequest(request) {
  const device = request.device.kind === "explicit"
    ? Object.freeze({ kind: "explicit", deviceId: request.device.deviceId })
    : Object.freeze({ kind: "system-default" });
  return Object.freeze({
    languageTag: Intl.getCanonicalLocales(request.languageTag)[0],
    device
  });
}

function payloadForProviderEvent(providerEvent, sessionId) {
  try {
    if (!isRecord(providerEvent)) return null;
    const type = providerEvent.type;
    if (!PROVIDER_EVENT_TYPES.has(type)) return null;

    const allowedKeys = type === "degraded"
      ? new Set(["type", "code"])
      : new Set(["type", "segmentId", "revision", "text", "languageTag", "startMs", "endMs"]);
    const keys = Object.keys(providerEvent);
    if (keys.some((key) => !allowedKeys.has(key))) return null;

    const payload = {};
    for (const key of keys) {
      if (key === "type") continue;
      const descriptor = Object.getOwnPropertyDescriptor(providerEvent, key);
      if (!descriptor || !Object.hasOwn(descriptor, "value")) return null;
      payload[key] = descriptor.value;
    }

    const probe = {
      version: 1,
      sessionId,
      eventSequence: 1,
      type,
      ...payload
    };
    if (validateDictationEvent(probe).length !== 0) return null;
    return { type, payload: Object.freeze(payload) };
  } catch {
    return null;
  }
}

/**
 * Host-side session ownership and event routing.
 *
 * isTrustedSender must verify the Electron sender's top-level frame and
 * origin; getOwnerKey must return its stable webContents object. The
 * controller is not an IPC registration helper and must only be called by
 * trusted main-process handlers.
 */
export function createDictationHostController({
  createSession,
  isTrustedSender,
  getOwnerKey,
  sendEvent,
  approvedLanguageTags,
  createSessionId = randomUUID,
  maxSessions = MAX_SESSIONS
} = {}) {
  if (typeof createSession !== "function" ||
      typeof isTrustedSender !== "function" ||
      typeof getOwnerKey !== "function" ||
      typeof sendEvent !== "function" ||
      typeof createSessionId !== "function") {
    throw new TypeError("host controller dependencies must be functions");
  }
  if (!isApprovedLanguageSet(approvedLanguageTags)) {
    throw new TypeError("approvedLanguageTags must be a non-empty Set of canonical language tags");
  }
  if (!Number.isSafeInteger(maxSessions) || maxSessions < 1 || maxSessions > MAX_SESSIONS) {
    throw new RangeError("maxSessions must be between 1 and 10");
  }

  const approvedTags = new Set(approvedLanguageTags);
  const sessions = new Map();
  const owners = new Map();

  function resolveOwner(sender) {
    try {
      if (!isTrustedSender(sender)) return null;
      const ownerKey = getOwnerKey(sender);
      return isOwnerKey(ownerKey) ? ownerKey : null;
    } catch {
      return null;
    }
  }

  function detach(record, { cancelSession = false } = {}) {
    if (record.closed) return;
    record.closed = true;
    record.state = "closed";
    record.pending.length = 0;
    record.abortController.abort();
    sessions.delete(record.sessionId);
    if (owners.get(record.ownerKey) === record.sessionId) owners.delete(record.ownerKey);

    const session = record.session;
    if (session) {
      const cleanup = cancelSession ? session.cancel : session.dispose;
      if (typeof cleanup === "function") {
        try {
          Promise.resolve(cleanup.call(session)).catch(() => {});
        } catch {
          // A destroyed renderer must not prevent host cleanup.
        }
      }
    }
  }

  function publish(record, type, payload = {}) {
    if (record.closed) return false;
    const event = {
      version: 1,
      sessionId: record.sessionId,
      eventSequence: record.stream.lastSequence + 1,
      type,
      ...payload
    };
    if (validateDictationEvent(event).length !== 0) return false;
    const accepted = record.stream.accept(event);
    if (!accepted.accepted) return false;

    try {
      const delivery = sendEvent(record.ownerKey, Object.freeze(event));
      if (delivery && typeof delivery.then === "function") {
        Promise.resolve(delivery).catch(() => {});
        throw new TypeError("sendEvent must deliver synchronously");
      }
    } catch {
      detach(record, { cancelSession: true });
      return false;
    }

    if (["stopped", "cancelled", "failed"].includes(type)) {
      detach(record, { cancelSession: type === "failed" });
    }
    return true;
  }

  function receiveProviderEvent(record, providerEvent) {
    if (record.closed) return false;
    const parsed = payloadForProviderEvent(providerEvent, record.sessionId);
    if (!parsed) return false;

    if (record.state === "starting") {
      if (record.pending.length >= MAX_PENDING_EVENTS) return false;
      record.pending.push(parsed);
      return true;
    }
    if (record.state === "listening" && PROVIDER_EVENT_TYPES.has(parsed.type)) {
      return publish(record, parsed.type, parsed.payload);
    }
    if (record.state === "stopping" && parsed.type === "final") {
      return publish(record, parsed.type, parsed.payload);
    }
    return false;
  }

  function findOwnedRecord(sender, sessionId) {
    const ownerKey = resolveOwner(sender);
    if (!ownerKey) return { error: "permission-denied" };
    const record = sessions.get(sessionId);
    if (!record || record.closed) return { error: "invalid-session" };
    if (record.ownerKey !== ownerKey) return { error: "permission-denied" };
    return { record };
  }

  async function start(sender, request) {
    const ownerKey = resolveOwner(sender);
    if (!ownerKey) return { ok: false, error: "permission-denied" };

    const errors = validateDictationStartRequest(request, { approvedLanguageTags: approvedTags });
    if (errors.length) return { ok: false, error: "invalid-request", details: errors };
    if (owners.has(ownerKey)) return { ok: false, error: "session-already-active" };
    if (sessions.size >= maxSessions) return { ok: false, error: "resource-limit" };

    let sessionId;
    try {
      sessionId = createSessionId();
    } catch {
      return { ok: false, error: "capture-failed" };
    }
    if (!isValidSessionId(sessionId) || sessions.has(sessionId)) {
      return { ok: false, error: "invalid-session" };
    }

    const record = {
      sessionId,
      ownerKey,
      state: "starting",
      session: null,
      stream: new DictationEventStream(sessionId),
      pending: [],
      abortController: new AbortController(),
      closed: false
    };
    sessions.set(sessionId, record);
    owners.set(ownerKey, sessionId);

    try {
      const session = await createSession({
        request: snapshotStartRequest(request),
        signal: record.abortController.signal,
        onEvent: (providerEvent) => receiveProviderEvent(record, providerEvent)
      });
      if (record.closed) {
        if (session && typeof session.cancel === "function") {
          try { await session.cancel(); } catch {}
        }
        if (session && typeof session.dispose === "function") {
          try { await session.dispose(); } catch {}
        }
        return { ok: false, error: "session-closed" };
      }
      record.session = session;
      if (!session || typeof session.start !== "function" ||
          typeof session.stop !== "function" || typeof session.cancel !== "function") {
        throw new TypeError("session adapter is missing a required lifecycle method");
      }

      const started = await session.start();
      if (record.closed || record.state !== "starting") {
        return { ok: false, error: "session-closed" };
      }
      if (!isRecord(started) ||
          Object.keys(started).length !== 1 ||
          !["streaming", "utterance"].includes(started.recognitionMode)) {
        throw new TypeError("session adapter returned an invalid recognition mode");
      }

      if (!publish(record, "started", { recognitionMode: started.recognitionMode })) {
        detach(record, { cancelSession: true });
        return { ok: false, error: "capture-failed" };
      }
      record.state = "listening";

      const pending = record.pending.splice(0);
      for (const item of pending) {
        if (!publish(record, item.type, item.payload)) {
          detach(record, { cancelSession: true });
          return { ok: false, error: "invalid-session-event" };
        }
      }
      return record.closed
        ? { ok: false, error: "session-closed" }
        : { ok: true, sessionId };
    } catch {
      if (!record.closed && record.state === "cancelling") {
        return { ok: false, error: "session-closed" };
      }
      if (!record.closed) {
        publish(record, "failed", { code: "capture-failed" });
        detach(record, { cancelSession: true });
      }
      return { ok: false, error: "capture-failed" };
    }
  }

  async function stop(sender, sessionId) {
    const found = findOwnedRecord(sender, sessionId);
    if (found.error) return { ok: false, error: found.error };
    const record = found.record;
    if (record.state !== "listening") return { ok: false, error: "session-busy" };

    record.state = "stopping";
    try {
      await record.session.stop();
      if (record.closed) return { ok: false, error: "invalid-session" };
      if (!publish(record, "stopped")) {
        detach(record, { cancelSession: true });
        return { ok: false, error: "invalid-session" };
      }
      return { ok: true };
    } catch {
      if (!record.closed) {
        publish(record, "failed", { code: "shutdown-failed" });
        detach(record, { cancelSession: true });
      }
      return { ok: false, error: "shutdown-failed" };
    }
  }

  async function cancel(sender, sessionId) {
    const found = findOwnedRecord(sender, sessionId);
    if (found.error) return { ok: false, error: found.error };
    const record = found.record;
    if (!["starting", "listening"].includes(record.state)) {
      return { ok: false, error: "session-busy" };
    }

    record.state = "cancelling";
    record.pending.length = 0;
    try {
      if (record.session) {
        await record.session.cancel();
      } else {
        record.abortController.abort();
      }
      if (record.closed) return { ok: false, error: "invalid-session" };
      if (!publish(record, "cancelled")) {
        detach(record, { cancelSession: true });
        return { ok: false, error: "invalid-session" };
      }
      return { ok: true };
    } catch {
      if (!record.closed) {
        publish(record, "failed", { code: "shutdown-failed" });
        detach(record, { cancelSession: true });
      }
      return { ok: false, error: "shutdown-failed" };
    }
  }

  async function ownerDestroyed(ownerKey) {
    if (!isOwnerKey(ownerKey)) return;
    const sessionId = owners.get(ownerKey);
    if (!sessionId) return;
    const record = sessions.get(sessionId);
    if (record) detach(record, { cancelSession: true });
  }

  return Object.freeze({ start, stop, cancel, ownerDestroyed });
}
