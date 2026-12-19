"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { randomUUID } = require("node:crypto");

const MAX_RECORD_BYTES = 32 * 1024;
const MAX_APPROVED_MODELS = 64;

function isModelId(value) {
  return typeof value === "string" && /^[a-f0-9]{64}$/u.test(value);
}

function safeApprovalRecord(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value) &&
    Object.keys(value).sort().join(",") === "approvedAt,licenseConfirmed,modelId,voicePermissionConfirmed" &&
    isModelId(value.modelId) &&
    value.licenseConfirmed === true &&
    value.voicePermissionConfirmed === true &&
    typeof value.approvedAt === "string" &&
    Number.isFinite(Date.parse(value.approvedAt));
}

function safeModel(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value) &&
    isModelId(value.modelId) &&
    typeof value.displayName === "string" &&
    typeof value.architecture === "string" &&
    typeof value.version === "string" &&
    Number.isSafeInteger(value.sampleRateHz) &&
    Number.isSafeInteger(value.featureDims) &&
    typeof value.usesF0 === "boolean" &&
    typeof value.authorClaim === "string" &&
    typeof value.licenseClaim === "string" &&
    Number.isSafeInteger(value.sizeBytes) &&
    value.sizeBytes > 0;
}

/**
 * Stores only local rights acknowledgements. Model content and audio are never copied.
 * The caller owns the trusted model directory and the content-derived model-ID set.
 */
function createLocalVoiceModelLibrary({ storagePath, modelsProvider, approvedModelIds }) {
  if (typeof storagePath !== "string" || !path.isAbsolute(storagePath) ||
      storagePath.includes("\0")) {
    throw new TypeError("storagePath must be an absolute main-process file path");
  }
  if (typeof modelsProvider !== "function") {
    throw new TypeError("modelsProvider must be a trusted native catalogue function");
  }
  if (!(approvedModelIds instanceof Set)) {
    throw new TypeError("approvedModelIds must be the shared trusted main-process Set");
  }

  const records = new Map();
  let initialized = false;
  let initializePromise = null;

  async function persist() {
    const directory = path.dirname(storagePath);
    await fs.mkdir(directory, { recursive: true, mode: 0o700 });
    const content = JSON.stringify({
      version: 1,
      models: [...records.values()].sort((a, b) => a.modelId.localeCompare(b.modelId))
    }) + "\n";
    if (Buffer.byteLength(content, "utf8") > MAX_RECORD_BYTES) {
      throw new Error("model-consent-store-limit");
    }
    const temporary = storagePath + "." + randomUUID() + ".tmp";
    try {
      await fs.writeFile(temporary, content, { encoding: "utf8", mode: 0o600, flag: "wx" });
      await fs.rename(temporary, storagePath);
      await fs.chmod(storagePath, 0o600).catch(() => {});
    } catch (error) {
      await fs.rm(temporary, { force: true }).catch(() => {});
      throw error;
    }
  }

  async function initialize() {
    if (initialized) return;
    if (initializePromise) return initializePromise;
    initializePromise = (async () => {
      await fs.mkdir(path.dirname(storagePath), { recursive: true, mode: 0o700 });
      let value = null;
      try {
        const stat = await fs.stat(storagePath);
        if (!stat.isFile() || stat.size > MAX_RECORD_BYTES) {
          throw new Error("model-consent-store-invalid");
        }
        value = JSON.parse(await fs.readFile(storagePath, "utf8"));
      } catch (error) {
        if (error?.code !== "ENOENT") throw new Error("model-consent-store-invalid");
      }
      if (value !== null) {
        if (value.version !== 1 || !Array.isArray(value.models) ||
            value.models.length > MAX_APPROVED_MODELS) {
          throw new Error("model-consent-store-invalid");
        }
        for (const record of value.models) {
          if (!safeApprovalRecord(record) || records.has(record.modelId)) {
            throw new Error("model-consent-store-invalid");
          }
          records.set(record.modelId, Object.freeze({ ...record }));
          approvedModelIds.add(record.modelId);
        }
      }
      initialized = true;
    })().finally(() => { initializePromise = null; });
    return initializePromise;
  }

  async function catalogue() {
    await initialize();
    const models = await modelsProvider();
    if (!Array.isArray(models) || models.length > MAX_APPROVED_MODELS * 4 ||
        models.some(model => !safeModel(model))) {
      throw new Error("model-catalogue-invalid");
    }
    return models;
  }

  return Object.freeze({
    approvedModelIds,

    async list() {
      const models = await catalogue();
      return models.map(model => Object.freeze({
        ...model,
        approved: records.has(model.modelId),
        approvedAt: records.get(model.modelId)?.approvedAt ?? null
      }));
    },

    async approve(command) {
      await initialize();
      if (command === null || typeof command !== "object" || Array.isArray(command) ||
          Object.keys(command).sort().join(",") !== "licenseConfirmed,modelId,voicePermissionConfirmed" ||
          !isModelId(command.modelId) ||
          command.licenseConfirmed !== true ||
          command.voicePermissionConfirmed !== true) {
        throw new Error("consent-required");
      }
      const models = await catalogue();
      if (!models.some(model => model.modelId === command.modelId)) {
        throw new Error("model-unavailable");
      }
      if (records.has(command.modelId)) {
        return Object.freeze({ modelId: command.modelId, approved: true });
      }
      if (records.size >= MAX_APPROVED_MODELS) throw new Error("resource-limit");
      const record = Object.freeze({
        modelId: command.modelId,
        licenseConfirmed: true,
        voicePermissionConfirmed: true,
        approvedAt: new Date().toISOString()
      });
      records.set(command.modelId, record);
      approvedModelIds.add(command.modelId);
      try {
        await persist();
      } catch (error) {
        records.delete(command.modelId);
        approvedModelIds.delete(command.modelId);
        throw error;
      }
      return Object.freeze({ modelId: command.modelId, approved: true });
    },

    async revoke(modelId) {
      await initialize();
      if (!isModelId(modelId)) throw new Error("model-unavailable");
      const previous = records.get(modelId);
      if (!previous) return Object.freeze({ modelId, approved: false });
      records.delete(modelId);
      approvedModelIds.delete(modelId);
      try {
        await persist();
      } catch (error) {
        records.set(modelId, previous);
        approvedModelIds.add(modelId);
        throw error;
      }
      return Object.freeze({ modelId, approved: false });
    }
  });
}

module.exports = { createLocalVoiceModelLibrary };
