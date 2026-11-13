import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  isSafeArtifactPath,
  validateModelPackManifest,
  verifyArtifactFiles
} from "../scripts/validate-model-pack.mjs";

const root = new URL("../", import.meta.url);
const schema = JSON.parse(readFileSync(new URL("schemas/model-pack-manifest.schema.json", root), "utf8"));
const example = JSON.parse(readFileSync(new URL("data/model-pack.example.json", root), "utf8"));
const languageCatalogue = JSON.parse(readFileSync(new URL("data/language-coverage.json", root), "utf8"));

function copyExample() {
  return structuredClone(example);
}

function makeApprovedPack(fileBytes = "model-bytes") {
  const bytes = Buffer.from(fileBytes);
  const pack = copyExample();
  pack.status = "approved-for-local-delivery";
  pack.audio_contract = { sample_format: "f32le", sample_rate_hz: 16000, channels: 1 };
  pack.artifacts = [{
    path: "models/recognizer.onnx",
    role: "model",
    size_bytes: bytes.length,
    sha256: createHash("sha256").update(bytes).digest("hex")
  }];
  pack.total_size_bytes = bytes.length;
  pack.licensing = { spdx_id: "MIT", review_status: "independently-reviewed", evidence_urls: ["https://example.org/licence"] };
  pack.provenance = { upstream_project: "Example model project", source_urls: ["https://example.org/model-card"], revision: "release-1", reviewed_at: "2026-11-13" };
  pack.language_claims = [{ tag: "en", claim_status: "upstream-claimed", evidence_urls: ["https://example.org/model-card"] }];
  return { pack, bytes };
}

test("accepts the metadata-only example without claiming that a model is installed", () => {
  assert.deepEqual(validateModelPackManifest(example, schema, languageCatalogue), []);
  assert.equal(example.artifacts.length, 0);
  assert.equal(example.status, "research-candidate");
});

test("requires the pinned Sherpa-ONNX runtime version", () => {
  const input = copyExample();
  input.runtime.version = "2.0.0";
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("runtime.version")));
});

test("rejects unsafe artifact paths", () => {
  for (const path of ["../weights.onnx", "/tmp/model.onnx", "C:/model.onnx", "models\\model.onnx", "./model.onnx", "models//model.onnx"]) {
    assert.equal(isSafeArtifactPath(path), false, "expected rejection for " + path);
  }
});

test("rejects traversal paths in a manifest", () => {
  const input = copyExample();
  input.artifacts = [{ path: "weights/../../escape.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) }];
  input.total_size_bytes = 1;
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("safe relative POSIX path")));
});

test("rejects duplicate artifact paths even when case differs", () => {
  const input = copyExample();
  input.artifacts = [
    { path: "models/model.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) },
    { path: "MODELS/MODEL.ONNX", role: "auxiliary", size_bytes: 1, sha256: "b".repeat(64) }
  ];
  input.total_size_bytes = 2;
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("duplicate artifact path")));
});

test("rejects artifact inventories whose declared total does not match their files", () => {
  const input = copyExample();
  input.artifacts = [{ path: "model.onnx", role: "model", size_bytes: 12, sha256: "a".repeat(64) }];
  input.total_size_bytes = 11;
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("total_size_bytes")));
});

test("accepts a valid language claim but never labels it verified", () => {
  const input = copyExample();
  input.language_claims = [{ tag: "en", claim_status: "upstream-claimed", evidence_urls: ["https://example.org/model-card"] }];
  assert.deepEqual(validateModelPackManifest(input, schema, languageCatalogue), []);
  input.language_claims[0].claim_status = "verified";
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("cannot mark recognition support verified")));
});

test("rejects language tags absent from the Brightdesk language catalogue", () => {
  const input = copyExample();
  input.language_claims = [{ tag: "zz-ZZ", claim_status: "upstream-claimed", evidence_urls: [] }];
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("absent from the Brightdesk language catalogue")));
});

test("rejects non-HTTPS provenance and evidence URLs", () => {
  const input = copyExample();
  input.provenance.source_urls = ["http://example.org/model-card"];
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("evidence URLs must use HTTPS")));
});

test("requires reviewed rights, real artifacts, and explicit audio constraints before local delivery approval", () => {
  const input = copyExample();
  input.status = "approved-for-local-delivery";
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("at least one artifact is required")));
  assert.ok(errors.some((error) => error.includes("independently reviewed SPDX licence")));
  assert.ok(errors.some((error) => error.includes("sample format, sample rate, and channel count")));
  assert.ok(errors.some((error) => error.includes("provenance source URL")));
});

test("approves a fully evidenced metadata record without weakening the local-only installation policy", () => {
  const { pack } = makeApprovedPack();
  assert.deepEqual(validateModelPackManifest(pack, schema, languageCatalogue), []);
  pack.installation.network_required = true;
  const errors = validateModelPackManifest(pack, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("installation.network_required")));
});

test("verifies the real file size and SHA-256 digest without loading a model into memory", async () => {
  const { pack, bytes } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-pack-"));
  try {
    mkdirSync(join(directory, "models"));
    writeFileSync(join(directory, "models/recognizer.onnx"), bytes);
    assert.deepEqual(await verifyArtifactFiles(pack, directory), []);
    writeFileSync(join(directory, "models/recognizer.onnx"), "tampered");
    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("size mismatch") || error.includes("SHA-256 mismatch")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects symlinked model files", async () => {
  const { pack } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-pack-link-"));
  try {
    mkdirSync(join(directory, "models"));
    const outside = join(directory, "outside.onnx");
    writeFileSync(outside, "model-bytes");
    symlinkSync(outside, join(directory, "models/recognizer.onnx"));
    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("symbolic links are not permitted")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
