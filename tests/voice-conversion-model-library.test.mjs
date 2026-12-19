import test from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { createLocalVoiceModelLibrary } from "../packages/bridge-contract/model-library.mjs";

const model = () => ({
  modelId: "a".repeat(64),
  displayName: "Local RVC voice",
  architecture: "v2",
  version: "2",
  sampleRateHz: 40000,
  featureDims: 768,
  usesF0: true,
  authorClaim: "Local author claim",
  licenseClaim: "MIT (unverified)",
  sizeBytes: 1024
});

async function fixture(models = [model()]) {
  const directory = await mkdtemp(path.join(tmpdir(), "brightdesk-voice-library-"));
  const approvedModelIds = new Set();
  const library = createLocalVoiceModelLibrary({
    storagePath: path.join(directory, "model-consent.json"),
    modelsProvider: async () => models,
    approvedModelIds
  });
  return { directory, approvedModelIds, library };
}

test("local models are unapproved until both rights acknowledgements are explicitly true", async () => {
  const value = await fixture();
  try {
    const [local] = await value.library.list();
    assert.equal(local.approved, false);
    assert.equal(local.approvedAt, null);
    await assert.rejects(
      value.library.approve({
        modelId: local.modelId,
        licenseConfirmed: true,
        voicePermissionConfirmed: false
      }),
      /consent-required/
    );
    assert.equal(value.approvedModelIds.has(local.modelId), false);
    await value.library.approve({
      modelId: local.modelId,
      licenseConfirmed: true,
      voicePermissionConfirmed: true
    });
    assert.equal(value.approvedModelIds.has(local.modelId), true);
    const [approved] = await value.library.list();
    assert.equal(approved.approved, true);
    assert.ok(Date.parse(approved.approvedAt));
    assert.equal(JSON.stringify(approved).includes(value.directory), false);
  } finally {
    await rm(value.directory, { recursive: true, force: true });
  }
});

test("approvals persist locally and are restored into the trusted model-ID set", async () => {
  const value = await fixture();
  try {
    const [local] = await value.library.list();
    await value.library.approve({
      modelId: local.modelId,
      licenseConfirmed: true,
      voicePermissionConfirmed: true
    });
    const persisted = JSON.parse(await readFile(path.join(value.directory, "model-consent.json"), "utf8"));
    assert.equal(persisted.version, 1);
    assert.equal(persisted.models[0].modelId, local.modelId);
    const restoredIds = new Set();
    const restored = createLocalVoiceModelLibrary({
      storagePath: path.join(value.directory, "model-consent.json"),
      modelsProvider: async () => [model()],
      approvedModelIds: restoredIds
    });
    const [restoredModel] = await restored.list();
    assert.equal(restoredModel.approved, true);
    assert.equal(restoredIds.has(local.modelId), true);
    await restored.revoke(local.modelId);
    assert.equal(restoredIds.has(local.modelId), false);
    const [revoked] = await restored.list();
    assert.equal(revoked.approved, false);
  } finally {
    await rm(value.directory, { recursive: true, force: true });
  }
});

test("replaced or removed local model content invalidates its previous approval", async () => {
  let entries = [model()];
  const value = await fixture();
  const library = createLocalVoiceModelLibrary({
    storagePath: path.join(value.directory, "content-bound-consent.json"),
    modelsProvider: async () => entries,
    approvedModelIds: value.approvedModelIds
  });
  try {
    await library.approve({
      modelId: entries[0].modelId,
      licenseConfirmed: true,
      voicePermissionConfirmed: true
    });
    assert.equal(value.approvedModelIds.has(entries[0].modelId), true);
    entries = [];
    assert.deepEqual(await library.list(), []);
    assert.equal(value.approvedModelIds.size, 0);
    const persisted = JSON.parse(await readFile(path.join(value.directory, "content-bound-consent.json"), "utf8"));
    assert.deepEqual(persisted.models, []);
  } finally {
    await rm(value.directory, { recursive: true, force: true });
  }
});

test("cannot approve an unknown or malformed content-derived model ID", async () => {
  const value = await fixture();
  try {
    await assert.rejects(
      value.library.approve({
        modelId: "b".repeat(64),
        licenseConfirmed: true,
        voicePermissionConfirmed: true
      }),
      /model-unavailable/
    );
    await assert.rejects(
      value.library.approve({
        modelId: "not-an-id",
        licenseConfirmed: true,
        voicePermissionConfirmed: true
      }),
      /consent-required/
    );
    assert.equal(value.approvedModelIds.size, 0);
  } finally {
    await rm(value.directory, { recursive: true, force: true });
  }
});

test("rejects model catalogue records containing unexpected filesystem-path fields", async () => {
  const invalid = { ...model(), path: "/private/model.vfrm" };
  const value = await fixture([invalid]);
  try {
    await assert.rejects(value.library.list(), /model-catalogue-invalid/);
  } finally {
    await rm(value.directory, { recursive: true, force: true });
  }
});
