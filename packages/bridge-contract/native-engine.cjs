"use strict";

const { spawn: defaultSpawn } = require("node:child_process");
const { randomUUID } = require("node:crypto");
const path = require("node:path");
const { DictationEventStream, validateDictationEvent } = require("./index.cjs");
const {
  VoiceConversionEventStream,
  validateVoiceConversionStartRequest,
  validateVoiceConversionEvent,
  VOICE_CONVERSION_ERROR_CODES
} = require("./conversion.cjs");
const ERROR_CODES = new Set(["permission-denied","no-input-device","no-output-device","device-busy","device-disappeared","unsupported-device-format","unsupported-language","model-unavailable","model-invalid","resource-limit","session-already-active","invalid-session","capture-failed","recognition-failed","conversion-failed","render-failed","shutdown-failed", ...VOICE_CONVERSION_ERROR_CODES]);
const MAX_LINE_BYTES = 64 * 1024;

function safeError(code) { const e = new Error(code); e.code = code; return e; }
function isRecord(v) { return v !== null && typeof v === "object" && !Array.isArray(v) && (Object.getPrototypeOf(v) === Object.prototype || Object.getPrototypeOf(v) === null); }
function exact(v, required, optional = []) { const allowed = new Set([...required, ...optional]); return isRecord(v) && required.every(k => Object.hasOwn(v, k)) && Object.keys(v).every(k => allowed.has(k)); }
function approvedEnv(source = process.env, modelDirectory) {
  const output = {};
  for (const key of ["PATH","SYSTEMROOT","WINDIR","TEMP","TMP","HOME","LANG","LC_ALL"]) {
    if (typeof source[key] === "string") output[key] = source[key];
  }
  if (modelDirectory !== undefined) output.BRIGHTDESK_VOICE_MODEL_DIRECTORY = modelDirectory;
  return output;
}

function createNativeVoiceEngineAdapter({
  executablePath,
  spawnImpl = defaultSpawn,
  environment = process.env,
  modelDirectory,
  startupTimeoutMs = 8000,
  requestTimeoutMs = 15000,
  maxPendingRequests = 16,
  maxLineBytes = MAX_LINE_BYTES,
  approvedModelIds = new Set()
}) {
  if (typeof executablePath !== "string" || !path.isAbsolute(executablePath)) {
    throw new TypeError("executablePath must be an absolute path to the packaged Brightdesk Voice host");
  }
  if (typeof spawnImpl !== "function") throw new TypeError("spawnImpl must be a child-process spawn function");
  if (modelDirectory !== undefined &&
      (typeof modelDirectory !== "string" || !path.isAbsolute(modelDirectory) || modelDirectory.includes("\0"))) {
    throw new TypeError("modelDirectory must be an absolute local model-library path");
  }
  const childEnvironment = approvedEnv(environment, modelDirectory);
  if (!Number.isSafeInteger(startupTimeoutMs) || startupTimeoutMs < 1000 ||
      !Number.isSafeInteger(requestTimeoutMs) || requestTimeoutMs < 1000 ||
      !Number.isSafeInteger(maxPendingRequests) || maxPendingRequests < 1 || maxPendingRequests > 64 ||
      !Number.isSafeInteger(maxLineBytes) || maxLineBytes < 1024 || maxLineBytes > MAX_LINE_BYTES) {
    throw new RangeError("native host timeout, queue or line limits are invalid");
  }

  let child = null;
  let startPromise = null;
  let ready = false;
  let disposed = false;
  let closed = false;
  let input = Buffer.alloc(0);
  const pending = new Map();
  const sessions = new Map();
  const conversionSessions = new Map();

  const rejectPending = (code) => {
    for (const [id, item] of pending) {
      clearTimeout(item.timer);
      item.reject(safeError(code));
      pending.delete(id);
    }
  };
  const failSessions = (code) => {
    for (const [sessionId, item] of sessions) {
      if (!item.terminal) {
        const event = {
          version: 1,
          sessionId,
          eventSequence: item.stream.lastSequence + 1,
          type: "failed",
          code: ERROR_CODES.has(code) ? code : "capture-failed"
        };
        item.terminal = true;
        try { item.emit(event); } catch { /* owning host is already closing */ }
        item.resolveTerminal?.(event);
      }
      sessions.delete(sessionId);
    }
    for (const [sessionId, item] of conversionSessions) {
      if (!item.terminal) {
        const event = {
          version: 1,
          sessionId,
          eventSequence: item.stream.lastSequence + 1,
          type: "failed",
          code: VOICE_CONVERSION_ERROR_CODES.includes(code) ? code : "conversion-failed"
        };
        if (item.stream.accept(event).accepted) {
          item.terminal = true;
          try { item.emit(Object.freeze(event)); } catch { /* owning host is already closing */ }
          item.resolveTerminal?.(event);
        }
      }
      conversionSessions.delete(sessionId);
    }
  };
  const failProcess = (code) => {
    if (closed) return;
    closed = true;
    ready = false;
    rejectPending(code);
    failSessions(code);
  };

  const parseMessage = (bytes) => {
    if (bytes.length === 0 || bytes.length > maxLineBytes) throw safeError("capture-failed");
    let message;
    try { message = JSON.parse(bytes.toString("utf8")); }
    catch { throw safeError("capture-failed"); }
    if (!isRecord(message) || message.protocol !== 1 || typeof message.type !== "string") {
      throw safeError("capture-failed");
    }
    return message;
  };

  const handleMessage = (message) => {
    if (message.type === "ready") {
      if (!exact(message, ["protocol","type","runtimeVersion"]) ||
          typeof message.runtimeVersion !== "string" || message.runtimeVersion.length > 64 ||
          ready) throw safeError("capture-failed");
      ready = true;
      return;
    }

    if (!ready) throw safeError("capture-failed");

    if (message.type === "response") {
      if (typeof message.requestId !== "string" || !pending.has(message.requestId)) return;
      const item = pending.get(message.requestId);
      if (message.ok === true && exact(message, ["protocol","type","requestId","ok","payload"])) {
        clearTimeout(item.timer);
        pending.delete(message.requestId);
        item.resolve(message.payload);
        return;
      }
      if (message.ok === false && exact(message, ["protocol","type","requestId","ok","errorCode"]) &&
          typeof message.errorCode === "string") {
        clearTimeout(item.timer);
        pending.delete(message.requestId);
        item.reject(safeError(ERROR_CODES.has(message.errorCode) ? message.errorCode : "capture-failed"));
        return;
      }
      throw safeError("capture-failed");
    }

    if (message.type === "event") {
      if (!exact(message, ["protocol","type","event"]) || validateDictationEvent(message.event).length) {
        throw safeError("recognition-failed");
      }
      const event = message.event;
      const session = sessions.get(event.sessionId);
      if (!session || session.terminal || !session.stream.accept(event).accepted) {
        throw safeError("recognition-failed");
      }
      if (["stopped","cancelled","failed"].includes(event.type)) session.terminal = true;
      try { session.emit(Object.freeze({ ...event })); }
      catch { throw safeError("recognition-failed"); }
      if (session.terminal) {
        session.resolveTerminal?.(event);
        sessions.delete(event.sessionId);
      }
      return;
    }

    if (message.type === "conversion-event") {
      if (!exact(message, ["protocol","type","event"]) || validateVoiceConversionEvent(message.event).length) {
        throw safeError("conversion-failed");
      }
      const event = message.event;
      const session = conversionSessions.get(event.sessionId);
      if (!session || session.terminal || !session.stream.accept(event).accepted) {
        throw safeError("conversion-failed");
      }
      if (["stopped","cancelled","failed"].includes(event.type)) session.terminal = true;
      try { session.emit(Object.freeze({ ...event })); }
      catch { throw safeError("conversion-failed"); }
      if (session.terminal) {
        session.resolveTerminal?.(event);
        conversionSessions.delete(event.sessionId);
      }
      return;
    }

    if (message.type === "fatal" && exact(message, ["protocol","type","code"]) &&
        typeof message.code === "string") {
      const code = ERROR_CODES.has(message.code) ? message.code : "capture-failed";
      failProcess(code);
      try { child?.kill(); } catch { /* process already exiting */ }
      return;
    }

    throw safeError("capture-failed");
  };

  const onStdout = (chunk) => {
    if (closed) return;
    const bytes = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
    input = input.length ? Buffer.concat([input, bytes]) : bytes;
    while (true) {
      const newline = input.indexOf(0x0a);
      if (newline < 0) break;
      const line = input.subarray(0, newline);
      input = input.subarray(newline + 1);
      try { handleMessage(parseMessage(line)); }
      catch (error) {
        const code = ERROR_CODES.has(error?.code) ? error.code : "capture-failed";
        failProcess(code);
        child?.kill();
        return;
      }
    }
    if (input.length > maxLineBytes) {
      failProcess("resource-limit");
      child?.kill();
    }
  };

  const ensureStarted = async () => {
    if (disposed || closed) throw safeError("shutdown-failed");
    if (ready) return;
    if (startPromise) return startPromise;

    startPromise = new Promise((resolve, reject) => {
      let settled = false;
      const timer = setTimeout(() => {
        if (settled) return;
        settled = true;
        failProcess("capture-failed");
        child?.kill();
        reject(safeError("capture-failed"));
      }, startupTimeoutMs);

      try {
        child = spawnImpl(executablePath, ["--protocol=v1"], {
          shell: false,
          windowsHide: true,
          stdio: ["pipe","pipe","ignore"],
          env: { ...childEnvironment }
        });
      } catch {
        clearTimeout(timer);
        settled = true;
        failProcess("capture-failed");
        reject(safeError("capture-failed"));
        return;
      }

      const onPipeError = () => {
        failProcess("capture-failed");
        child?.kill();
      };
      child.stdin?.on("error", onPipeError);
      child.stdout?.on("error", onPipeError);
      child.stdout?.on("data", onStdout);
      child.on("error", () => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        failProcess("capture-failed");
        reject(safeError("capture-failed"));
      });
      child.on("close", () => {
        failProcess("capture-failed");
        if (!settled) {
          settled = true;
          clearTimeout(timer);
          reject(safeError("capture-failed"));
        }
      });

      const pollReady = () => {
        if (settled) return;
        if (closed) {
          settled = true;
          clearTimeout(timer);
          reject(safeError("capture-failed"));
        } else if (ready) {
          settled = true;
          clearTimeout(timer);
          resolve();
        } else {
          setTimeout(pollReady, 10);
        }
      };
      pollReady();
    }).finally(() => {
      if (!ready) startPromise = null;
    });
    return startPromise;
  };

  const sendRequest = async (method, payload) => {
    await ensureStarted();
    if (disposed || closed || !child?.stdin || child.stdin.destroyed) throw safeError("shutdown-failed");
    if (pending.size >= maxPendingRequests) throw safeError("resource-limit");
    const requestId = randomUUID();
    const message = JSON.stringify({ protocol: 1, type: "request", requestId, method, payload });
    if (Buffer.byteLength(message, "utf8") > maxLineBytes) throw safeError("resource-limit");

    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (!pending.has(requestId)) return;
        pending.delete(requestId);
        reject(safeError("shutdown-failed"));
        // A timed-out native command has an unknown outcome. Terminate the
        // process so capture cannot remain active behind a lost response.
        failProcess("shutdown-failed");
        try { child?.kill(); } catch { /* process already closed */ }
      }, requestTimeoutMs);
      pending.set(requestId, { resolve, reject, timer });
      try { child.stdin.write(message + "\n"); }
      catch {
        clearTimeout(timer);
        pending.delete(requestId);
        reject(safeError("capture-failed"));
      }
    });
  };

  const awaitTerminal = (session) => new Promise((resolve, reject) => {
    if (session.terminal) return resolve();
    session.resolveTerminal = resolve;
    session.terminalTimer = setTimeout(() => {
      sessions.delete(session.sessionId);
      reject(safeError("shutdown-failed"));
    }, requestTimeoutMs);
  });

  const voiceConversion = Object.freeze({
    async listInputDevices() {
      const result = await sendRequest("listInputDevices", {});
      if (!exact(result, ["devices"]) || !Array.isArray(result.devices)) throw safeError("capture-failed");
      return result.devices;
    },
    async listOutputDevices() {
      const result = await sendRequest("listOutputDevices", {});
      if (!exact(result, ["devices"]) || !Array.isArray(result.devices)) throw safeError("no-output-device");
      return result.devices;
    },
    async listLocalModels() {
      const result = await sendRequest("listLocalModels", {});
      if (!exact(result, ["models"]) || !Array.isArray(result.models)) throw safeError("model-unavailable");
      return result.models;
    },
    async start({ sessionId, request, emit }) {
      if (typeof sessionId !== "string" || !sessionId || typeof emit !== "function" ||
          sessions.size > 0 || conversionSessions.size > 0 || conversionSessions.has(sessionId)) {
        throw safeError("session-already-active");
      }
      const errors = validateVoiceConversionStartRequest(request, { approvedModelIds });
      if (errors.length) {
        throw safeError(errors.some(value => value.includes("modelId")) ? "model-unavailable" : "conversion-failed");
      }
      const session = {
        sessionId,
        emit,
        stream: new VoiceConversionEventStream(sessionId),
        terminal: false
      };
      conversionSessions.set(sessionId, session);
      try {
        const result = await sendRequest("startVoiceConversion", {
          sessionId,
          modelId: request.modelId,
          inputDevice: request.inputDevice,
          outputDevice: request.outputDevice,
          inputFormat: request.inputFormat,
          outputFormat: request.outputFormat
        });
        if (!exact(result, ["accepted"]) || result.accepted !== true || !session.stream.isStarted) {
          throw safeError("conversion-failed");
        }
      } catch (error) {
        conversionSessions.delete(sessionId);
        throw error;
      }
    },
    async stop(sessionId) {
      const session = conversionSessions.get(sessionId);
      if (!session) return;
      try {
        await sendRequest("stopVoiceConversion", { sessionId });
        await awaitTerminal(session);
        if (session.terminalTimer) clearTimeout(session.terminalTimer);
      } catch {
        failProcess("shutdown-failed");
        try { child?.kill(); } catch { /* process already closed */ }
        throw safeError("shutdown-failed");
      }
    },
    async cancel(sessionId) {
      const session = conversionSessions.get(sessionId);
      if (!session) return;
      try {
        await sendRequest("cancelVoiceConversion", { sessionId });
        await awaitTerminal(session);
        if (session.terminalTimer) clearTimeout(session.terminalTimer);
      } catch {
        failProcess("shutdown-failed");
        try { child?.kill(); } catch { /* process already closed */ }
        throw safeError("shutdown-failed");
      }
    }
  });

  return Object.freeze({
    voiceConversion,
    async listInputDevices() {
      const result = await sendRequest("listInputDevices", {});
      if (!exact(result, ["devices"]) || !Array.isArray(result.devices)) throw safeError("capture-failed");
      return result.devices;
    },

    async start({ sessionId, request, emit }) {
      if (typeof sessionId !== "string" || !sessionId || typeof emit !== "function" ||
          sessions.has(sessionId) || sessions.size > 0 || conversionSessions.size > 0) throw safeError("invalid-session");
      const session = {
        sessionId,
        emit,
        stream: new DictationEventStream(sessionId),
        terminal: false
      };
      sessions.set(sessionId, session);
      try {
        const result = await sendRequest("start", {
          sessionId,
          languageTag: request.languageTag,
          device: request.device
        });
        if (!exact(result, ["accepted"]) || result.accepted !== true) throw safeError("capture-failed");
      } catch (error) {
        sessions.delete(sessionId);
        throw error;
      }
    },

    async stop(sessionId) {
      const session = sessions.get(sessionId);
      if (!session) return;
      try {
        await sendRequest("stop", { sessionId });
        await awaitTerminal(session);
        if (session.terminalTimer) clearTimeout(session.terminalTimer);
      } catch {
        failProcess("shutdown-failed");
        try { child?.kill(); } catch { /* process already closed */ }
        throw safeError("shutdown-failed");
      }
    },

    async cancel(sessionId) {
      const session = sessions.get(sessionId);
      if (!session) return;
      try {
        await sendRequest("cancel", { sessionId });
        await awaitTerminal(session);
        if (session.terminalTimer) clearTimeout(session.terminalTimer);
      } catch {
        failProcess("shutdown-failed");
        try { child?.kill(); } catch { /* process already closed */ }
        throw safeError("shutdown-failed");
      }
    },

    async dispose() {
      if (disposed) return;
      for (const sessionId of [...sessions.keys()]) {
        try { await this.cancel(sessionId); } catch { /* shutdown continues */ }
      }
      for (const sessionId of [...conversionSessions.keys()]) {
        try { await voiceConversion.cancel(sessionId); } catch { /* shutdown continues */ }
      }
      disposed = true;
      failProcess("shutdown-failed");
      try { child?.stdin?.end(); } catch { /* shutdown continues */ }
      try { child?.kill(); } catch { /* process already closed */ }
    }
  });
}

module.exports = { createNativeVoiceEngineAdapter };
