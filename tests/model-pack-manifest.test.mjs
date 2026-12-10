import test from "node:test";
import assert from "node:assert/strict";
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  isSafeArtifactPath,
  parseModelPackArguments,
  validateModelPackManifest,
  validateFiles,
  verifyArtifactFiles,
  verifyManifestSignature
} from "../scripts/validate-model-pack.mjs";

const root = new URL("../", import.meta.url);
const schema = JSON.parse(readFileSync(new URL("schemas/model-pack-manifest.schema.json", root), "utf8"));
const example = JSON.parse(readFileSync(new URL("data/model-pack.example.json", root), "utf8"));
const languageCatalogue = JSON.parse(readFileSync(new URL("data/language-coverage.json", root), "utf8"));

function copyExample() {
  return structuredClone(example);
}

function writeTrustedKeyring(packDirectory, publicKey, { keyId = "test-key-01", status = "active", publicKeyPem } = {}) {
  const keyringPath = packDirectory + ".trusted-keyring.json";
  writeFileSync(keyringPath, JSON.stringify({
    schema_version: "1.0.0",
    keys: [{
      key_id: keyId,
      algorithm: "ed25519",
      purpose: "model-pack-signing",
      status,
      public_key_pem: publicKeyPem ?? publicKey.export({ type: "spki", format: "pem" }).toString()
    }]
  }));
  return keyringPath;
}

function makeApprovedPack(fileBytes = "model-bytes") {
  const bytes = Buffer.from(fileBytes);
  const pack = copyExample();
  pack.status = "approved-for-local-delivery";
  pack.authenticity = { signature_algorithm: "ed25519", signature_path: "signatures/manifest.ed25519", signing_key_id: "test-key-01" };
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

test("rejects Windows-trimmed and reserved device path segments", () => {
  const rejected = [
    "models/trailing./weights.onnx",
    "models/trailing /weights.onnx",
    " models/recognizer.onnx",
    "models/CON",
    "models/CON.txt",
    "models/CON .txt",
    "models/PRN .onnx",
    "models/COM1 .bin",
    "models/LPT³ .onnx",
    "models/CONIN$",
    "models/conin$.txt",
    "models/CONOUT$",
    "models/conout$.log",
    "models/nUl.tar.gz",
    "models/PRN",
    "models/AUX.onnx",
    "models/COM1",
    "models/com9.onnx",
    "models/LPT1",
    "models/lpt9.onnx",
    "models/COM¹.txt",
    "models/LPT³",
    "models/voice?.onnx",
    "models/voice*.onnx",
    "models/voice|audio.onnx",
    'models/voice".onnx',
    "models/voice<draft>.onnx",
    "models/voice\u0001.onnx"
  ];

  for (const path of rejected) {
    assert.equal(isSafeArtifactPath(path), false, "expected rejection for " + path);
  }

  assert.equal(isSafeArtifactPath("models/.cache/CONSOLE.txt"), true);
});

test("rejects NUL characters in artifact path segments", () => {
  const rejected = [
    "models/voice\\u0000.onnx",
    "models/\\u0000/weights.onnx"
  ];

  for (const path of rejected) {
    assert.equal(isSafeArtifactPath(path), false, "expected rejection for a NUL character in " + JSON.stringify(path));
  }
});

test("rejects traversal paths in a manifest", () => {
  const input = copyExample();
  input.artifacts = [{ path: "weights/../../escape.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) }];
  input.total_size_bytes = 1;
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("safe relative POSIX path")));
});

test("rejects Greek final-sigma path aliases under Unicode case folding", () => {
  const input = copyExample();
  input.artifacts = [
    { path: "models/ΟΣ.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) },
    { path: "models/οσ.onnx", role: "auxiliary", size_bytes: 1, sha256: "b".repeat(64) }
  ];
  input.total_size_bytes = 2;

  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("duplicate artifact path")));
});

test("rejects full Unicode default case-fold aliases, including multi-character mappings", () => {
  const input = copyExample();
  const aliases = [
    ["models/straße.onnx", "models/STRASSE.onnx"],
    ["models/µ.onnx", "models/μ.onnx"],
    ["models/ﬃ.onnx", "models/FFI.onnx"],
    ["models/ԱՅԲ.onnx", "models/այբ.onnx"],
    ["models/Ꭰ.onnx", "models/ꭰ.onnx"]
  ];

  input.artifacts = aliases.flatMap(([first, second]) => [
    { path: first, role: "model", size_bytes: 1, sha256: "a".repeat(64) },
    { path: second, role: "auxiliary", size_bytes: 1, sha256: "b".repeat(64) }
  ]);
  input.total_size_bytes = aliases.length * 2;

  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.equal(
    errors.filter((error) => error.includes("duplicate artifact path")).length,
    aliases.length
  );
});

test("keeps default non-Turkic dotless-i distinct from ordinary i", () => {
  const input = copyExample();
  input.artifacts = [
    { path: "models/ı.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) },
    { path: "models/i.onnx", role: "auxiliary", size_bytes: 1, sha256: "b".repeat(64) }
  ];
  input.total_size_bytes = 2;

  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.equal(errors.some((error) => error.includes("duplicate artifact path")), false);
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

test("rejects artifact paths that collide after Unicode normalization", () => {
  const input = copyExample();
  input.artifacts = [
    { path: "models/café.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) },
    { path: "models/café.onnx", role: "auxiliary", size_bytes: 1, sha256: "b".repeat(64) }
  ];
  input.total_size_bytes = 2;
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("duplicate artifact path")));
});

test("fails closed on malformed or unsafe artifact entries when verification is called directly", async () => {
  const input = copyExample();
  input.artifacts = [
    null,
    { path: "../escape.onnx", role: "model", size_bytes: 1, sha256: "a".repeat(64) }
  ];
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-invalid-artifact-inventory-"));
  try {
    const errors = await verifyArtifactFiles(input, directory);
    assert.equal(errors.length, 2);
    assert.ok(errors.some((error) => error.includes("invalid artifact record")));
    assert.ok(errors.some((error) => error.includes("unsafe relative artifact path")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects a signature path that overlaps a model artifact", () => {
  const input = copyExample();
  input.artifacts = [{ path: "signatures/manifest.ed25519", role: "auxiliary", size_bytes: 64, sha256: "a".repeat(64) }];
  input.total_size_bytes = 64;
  input.authenticity.signature_path = "signatures/manifest.ed25519";
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("must not overlap an artifact path")));
});

test("rejects a signature path that overlaps an artifact after Unicode normalization", () => {
  const input = copyExample();
  input.artifacts = [{
    path: "signatures/café.ed25519",
    role: "auxiliary",
    size_bytes: 64,
    sha256: "a".repeat(64)
  }];
  input.total_size_bytes = 64;
  input.authenticity.signature_path = "signatures/café.ed25519";
  const errors = validateModelPackManifest(input, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("must not overlap an artifact path")));
});

test("rejects artifact sizes above JavaScript's safe integer limit", () => {
  const { pack } = makeApprovedPack();
  const unsafeSize = Number.MAX_SAFE_INTEGER + 1;
  pack.artifacts[0].size_bytes = unsafeSize;
  pack.total_size_bytes = unsafeSize;

  const errors = validateModelPackManifest(pack, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("size_bytes must be a positive safe integer")));
});

test("rejects aggregate model-pack sizes above JavaScript's safe integer limit", () => {
  const { pack } = makeApprovedPack();
  pack.total_size_bytes = Number.MAX_SAFE_INTEGER + 1;

  const errors = validateModelPackManifest(pack, schema, languageCatalogue);
  assert.ok(errors.some((error) => error.includes("total_size_bytes must be a non-negative safe integer")));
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
  assert.ok(errors.some((error) => error.includes("detached Ed25519 signature")));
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

test("validates a detached Ed25519 manifest signature against a locally trusted keyring", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-signed-pack-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(
      join(directory, pack.authenticity.signature_path),
      sign(null, manifestBytes, privateKey)
    );
    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const signatureErrors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.deepEqual(signatureErrors, []);
    const embeddedKeyring = join(directory, "embedded-keyring.json");
    writeFileSync(embeddedKeyring, readFileSync(keyringPath));
    const embeddedErrors = verifyManifestSignature(pack, manifestPath, directory, embeddedKeyring);
    assert.ok(embeddedErrors.some((error) => error.includes("outside the model-pack directory")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects a tampered manifest after a valid signature was created", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-tampered-pack-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    writeFileSync(manifestPath, Buffer.from(JSON.stringify({ ...pack, display_name: "Tampered" }, null, 2) + "\n"));
    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const tamperedManifest = JSON.parse(readFileSync(manifestPath, "utf8"));
    const errors = verifyManifestSignature(tamperedManifest, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("verification failed")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects revoked signing keys", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-revoked-pack-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    const keyringPath = writeTrustedKeyring(directory, publicKey, { status: "revoked" });
    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("revoked")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects a signature stored behind a symlink", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-signature-link-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    const outside = join(directory, "outside.sig");
    writeFileSync(outside, sign(null, manifestBytes, privateKey));
    symlinkSync(outside, join(directory, pack.authenticity.signature_path));
    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("symbolic links are not permitted")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});


test("rejects a manifest file stored behind a symlink", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-manifest-link-"));
  const outsideManifest = mkdtempSync(join(tmpdir(), "brightdesk-manifest-real-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const realManifestPath = join(outsideManifest, "manifest.json");
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(realManifestPath, manifestBytes);
    symlinkSync(realManifestPath, manifestPath);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("symbolic links are not permitted")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(outsideManifest, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects a signature stored inside a symlinked parent directory", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-signature-parent-link-"));
  const outsideSignatures = mkdtempSync(join(tmpdir(), "brightdesk-signature-parent-real-"));
  try {
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(outsideSignatures, "manifest.ed25519"), sign(null, manifestBytes, privateKey));
    symlinkSync(outsideSignatures, join(directory, "signatures"), "dir");
    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("symbolic links are not permitted")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(outsideSignatures, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});


test("rejects private-key PEM material in the trusted public-key ring", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-private-keyring-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    const privateKeyPem = privateKey.export({ type: "pkcs8", format: "pem" }).toString();
    const keyringPath = writeTrustedKeyring(directory, publicKey, { publicKeyPem: privateKeyPem });
    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("public keys only")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});


test("rejects a trusted keyring supplied through a symbolic link", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-keyring-link-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    const trustedKeyring = writeTrustedKeyring(directory, publicKey);
    const linkedKeyring = directory + ".keyring-link.json";
    symlinkSync(trustedKeyring, linkedKeyring);
    const errors = verifyManifestSignature(pack, manifestPath, directory, linkedKeyring);
    assert.ok(errors.length > 0);
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
    rmSync(directory + ".keyring-link.json", { force: true });
  }
});

test("rejects an unknown signing key ID even when the detached signature is otherwise valid", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-unknown-key-pack-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    const keyringPath = writeTrustedKeyring(directory, publicKey, { keyId: "different-key-01" });
    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("exactly one trusted key")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects a trusted keyring larger than the bounded verification limit", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-oversized-keyring-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));
    const keyringPath = writeTrustedKeyring(directory, publicKey);
    writeFileSync(keyringPath, Buffer.alloc(1024 * 1024 + 1, 0x20));

    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("exceeds the 1048576 byte verification limit")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects duplicate trusted entries for the selected signing key", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-duplicate-key-pack-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));

    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const keyring = JSON.parse(readFileSync(keyringPath, "utf8"));
    keyring.keys.push({ ...keyring.keys[0] });
    writeFileSync(keyringPath, JSON.stringify(keyring));

    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("duplicate key ID")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects an oversized manifest before the CLI validation path parses it", () => {
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-oversized-manifest-"));
  const manifestPath = join(directory, "manifest.json");
  try {
    writeFileSync(manifestPath, Buffer.alloc(1024 * 1024 + 1, 0x20));
    assert.throws(
      () => validateFiles(
        manifestPath,
        new URL("../schemas/model-pack-manifest.schema.json", import.meta.url),
        new URL("../data/language-coverage.json", import.meta.url)
      ),
      /exceeds the 1048576 byte verification limit/
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("parses supported model-pack CLI arguments in either option order", () => {
  assert.deepEqual(
    parseModelPackArguments(["packs/model.json", "--files-root", "packs", "--trusted-keyring", "keys.json"]),
    { manifestPath: "packs/model.json", filesRoot: "packs", keyringPath: "keys.json" }
  );
  assert.deepEqual(
    parseModelPackArguments(["--trusted-keyring", "keys.json", "--files-root", "packs", "packs/model.json"]),
    { manifestPath: "packs/model.json", filesRoot: "packs", keyringPath: "keys.json" }
  );
});

test("rejects duplicate model-pack CLI options", () => {
  assert.throws(
    () => parseModelPackArguments(["--files-root", "one", "--files-root", "two"]),
    /may only be specified once/
  );
});

test("rejects unknown model-pack CLI options", () => {
  assert.throws(
    () => parseModelPackArguments(["--allow-network", "manifest.json"]),
    /unknown option: --allow-network/
  );
});

test("rejects multiple positional model-pack manifests", () => {
  assert.throws(
    () => parseModelPackArguments(["one.json", "two.json"]),
    /only one manifest path may be supplied/
  );
});

test("rejects a trusted-keyring option for an unsigned manifest", () => {
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-unused-keyring-option-"));
  try {
    const manifestPath = join(directory, "manifest.json");
    writeFileSync(manifestPath, JSON.stringify(example));
    const scriptPath = fileURLToPath(new URL("../scripts/validate-model-pack.mjs", import.meta.url));
    const result = spawnSync(
      process.execPath,
      [scriptPath, manifestPath, "--trusted-keyring", join(directory, "unused-keyring.json")],
      { encoding: "utf8" }
    );

    assert.equal(result.error, undefined, result.error?.message);
    assert.equal(result.status, 1, result.stdout + result.stderr);
    assert.match(
      result.stderr,
      /--trusted-keyring requires a manifest with detached signature metadata/
    );
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects model-pack CLI options without values", () => {
  assert.throws(
    () => parseModelPackArguments(["--trusted-keyring"]),
    /--trusted-keyring requires a file path/
  );
});

test("rejects a symlinked pack root for both artifact and signature verification", async () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-symlinked-pack-root-"));
  const realPackRoot = join(directory, "real-pack");
  const linkedPackRoot = join(directory, "pack-link");
  try {
    mkdirSync(join(realPackRoot, "models"), { recursive: true });
    mkdirSync(join(realPackRoot, "signatures"));
    const { pack, bytes } = makeApprovedPack();
    writeFileSync(join(realPackRoot, "models/recognizer.onnx"), bytes);

    const manifestPath = join(realPackRoot, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(
      join(realPackRoot, pack.authenticity.signature_path),
      sign(null, manifestBytes, privateKey)
    );
    const keyringPath = writeTrustedKeyring(realPackRoot, publicKey);
    symlinkSync(realPackRoot, linkedPackRoot, "dir");

    const artifactErrors = await verifyArtifactFiles(pack, linkedPackRoot);
    const signatureErrors = verifyManifestSignature(
      pack,
      join(linkedPackRoot, "manifest.json"),
      linkedPackRoot,
      keyringPath
    );

    assert.ok(artifactErrors.some((error) => error.includes("pack root must not be a symbolic link")));
    assert.ok(signatureErrors.some((error) => error.includes("pack root must not be a symbolic link")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(realPackRoot + ".trusted-keyring.json", { force: true });
  }
});

test("rejects model artifacts reached through a symlinked parent directory", async () => {
  const { pack } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-artifact-parent-link-"));
  const outsideModels = mkdtempSync(join(tmpdir(), "brightdesk-artifact-parent-real-"));
  try {
    writeFileSync(join(outsideModels, "recognizer.onnx"), "model-bytes");
    symlinkSync(outsideModels, join(directory, "models"), "dir");
    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("symbolic links are not permitted")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(outsideModels, { recursive: true, force: true });
  }
});

test("rejects a FIFO trusted keyring without blocking", {
  skip: process.platform === "win32",
  timeout: 3000
}, () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-fifo-keyring-"));
  try {
    mkdirSync(join(directory, "pack"));
    mkdirSync(join(directory, "pack/signatures"));
    const packDirectory = join(directory, "pack");
    const pack = makeApprovedPack().pack;
    const manifestPath = join(packDirectory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(
      join(packDirectory, pack.authenticity.signature_path),
      sign(null, manifestBytes, privateKey)
    );
    const fifoKeyring = join(directory, "trusted-keyring.fifo");
    execFileSync("mkfifo", [fifoKeyring]);

    const errors = verifyManifestSignature(pack, manifestPath, packDirectory, fifoKeyring);
    assert.ok(errors.some((error) => error.includes("not a regular file")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects a keyring whose symlinked parent resolves inside the model pack", () => {
  const { publicKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-keyring-parent-link-"));
  try {
    const packDirectory = join(directory, "pack");
    mkdirSync(join(packDirectory, "signatures"), { recursive: true });
    const pack = makeApprovedPack().pack;
    const manifestPath = join(packDirectory, "manifest.json");
    writeFileSync(manifestPath, JSON.stringify(pack, null, 2) + String.fromCharCode(10));
    writeFileSync(join(packDirectory, pack.authenticity.signature_path), Buffer.alloc(64));

    const linkedParent = join(directory, "trusted-location");
    symlinkSync(packDirectory, linkedParent, "dir");
    const linkedKeyring = join(linkedParent, "trusted-keyring.json");
    writeFileSync(linkedKeyring, JSON.stringify({
      schema_version: "1.0.0",
      keys: [{
        key_id: "test-key-01",
        algorithm: "ed25519",
        purpose: "model-pack-signing",
        status: "active",
        public_key_pem: publicKey.export({ type: "spki", format: "pem" }).toString()
      }]
    }));

    const errors = verifyManifestSignature(pack, manifestPath, packDirectory, linkedKeyring);
    assert.ok(errors.some((error) => error.includes("outside the model-pack directory")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects FIFO model artifacts without blocking", {
  skip: process.platform === "win32",
  timeout: 3000
}, async () => {
  const { pack } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-fifo-artifact-"));
  try {
    mkdirSync(join(directory, "models"));
    execFileSync("mkfifo", [join(directory, "models/recognizer.onnx")]);
    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("not a regular file")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects duplicate artifact paths when the file verifier is called directly", async () => {
  const { pack, bytes } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-direct-duplicate-artifact-"));
  try {
    mkdirSync(join(directory, "models"));
    writeFileSync(join(directory, "models/recognizer.onnx"), bytes);
    pack.artifacts.push({ ...pack.artifacts[0] });

    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("duplicate artifact path")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects duplicate artifact paths after Unicode normalization in direct file verification", async () => {
  const { pack, bytes } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-direct-unicode-duplicate-artifact-"));
  try {
    mkdirSync(join(directory, "models"));
    pack.artifacts[0].path = "models/café.onnx";
    writeFileSync(join(directory, pack.artifacts[0].path), bytes);
    pack.artifacts.push({
      ...pack.artifacts[0],
      path: "models/café.onnx"
    });

    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("duplicate artifact path")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects malformed size and SHA-256 declarations in direct artifact verification", async () => {
  const { pack } = makeApprovedPack();
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-direct-invalid-artifact-metadata-"));
  try {
    pack.artifacts[0].size_bytes = 0;
    pack.artifacts[0].sha256 = "not-a-digest";

    const errors = await verifyArtifactFiles(pack, directory);
    assert.ok(errors.some((error) => error.includes("size_bytes must be a positive safe integer")));
    assert.ok(errors.some((error) => error.includes("sha256 must be a lowercase 64-character hexadecimal digest")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects an artifact pathname replaced while its opened file is being hashed", { timeout: 5000 }, async () => {
  const original = Buffer.alloc(16 * 1024 * 1024, 0x41);
  const replacement = Buffer.alloc(original.length, 0x42);
  const { pack } = makeApprovedPack(original);
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-artifact-path-replaced-during-hash-"));
  try {
    mkdirSync(join(directory, "models"));
    const artifactPath = join(directory, "models/recognizer.onnx");
    writeFileSync(artifactPath, original);

    const verification = verifyArtifactFiles(pack, directory);
    const modelsDirectory = join(directory, "models");
    setImmediate(() => {
      renameSync(modelsDirectory, modelsDirectory + ".original");
      mkdirSync(modelsDirectory);
      writeFileSync(artifactPath, replacement);
    });
    const errors = await verification;

    assert.ok(errors.some((error) => error.includes("file path changed while it was being opened")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects a model artifact modified while its digest is being calculated", { timeout: 5000 }, async () => {
  const original = Buffer.alloc(16 * 1024 * 1024, 0x41);
  const replacement = Buffer.alloc(original.length, 0x42);
  const { pack } = makeApprovedPack(original);
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-artifact-mutated-during-hash-"));
  try {
    mkdirSync(join(directory, "models"));
    const artifactPath = join(directory, "models/recognizer.onnx");
    writeFileSync(artifactPath, original);

    const verification = verifyArtifactFiles(pack, directory);
    setImmediate(() => writeFileSync(artifactPath, replacement));
    const errors = await verification;

    assert.ok(errors.some((error) => error.includes("changed during hashing") || error.includes("SHA-256 mismatch")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("rejects private-key PEM material in an unused trusted keyring entry", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-unused-private-key-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + String.fromCharCode(10));
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));

    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const keyring = JSON.parse(readFileSync(keyringPath, "utf8"));
    keyring.keys.push({
      key_id: "unused-key-02",
      algorithm: "ed25519",
      purpose: "model-pack-signing",
      status: "active",
      public_key_pem: privateKey.export({ type: "pkcs8", format: "pem" }).toString()
    });
    writeFileSync(keyringPath, JSON.stringify(keyring));

    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("public keys only")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects multiple public-key PEM blocks in one trusted keyring entry", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const { publicKey: secondPublicKey } = generateKeyPairSync("ed25519");
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-multiple-pem-blocks-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + "\n");
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));

    const firstPem = publicKey.export({ type: "spki", format: "pem" }).toString().trim();
    const secondPem = secondPublicKey.export({ type: "spki", format: "pem" }).toString().trim();
    const keyringPath = writeTrustedKeyring(directory, publicKey, {
      publicKeyPem: firstPem + "\n" + secondPem
    });

    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("invalid PEM public key")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});

test("rejects a non-Ed25519 key in an unused trusted keyring entry", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const { publicKey: otherPublicKey } = generateKeyPairSync("ec", { namedCurve: "prime256v1" });
  const directory = mkdtempSync(join(tmpdir(), "brightdesk-unused-noned25519-key-"));
  try {
    mkdirSync(join(directory, "signatures"));
    const pack = makeApprovedPack().pack;
    const manifestPath = join(directory, "manifest.json");
    const manifestBytes = Buffer.from(JSON.stringify(pack, null, 2) + String.fromCharCode(10));
    writeFileSync(manifestPath, manifestBytes);
    writeFileSync(join(directory, pack.authenticity.signature_path), sign(null, manifestBytes, privateKey));

    const keyringPath = writeTrustedKeyring(directory, publicKey);
    const keyring = JSON.parse(readFileSync(keyringPath, "utf8"));
    keyring.keys.push({
      key_id: "unused-key-ec",
      algorithm: "ed25519",
      purpose: "model-pack-signing",
      status: "active",
      public_key_pem: otherPublicKey.export({ type: "spki", format: "pem" }).toString()
    });
    writeFileSync(keyringPath, JSON.stringify(keyring));

    const errors = verifyManifestSignature(pack, manifestPath, directory, keyringPath);
    assert.ok(errors.some((error) => error.includes("invalid PEM public key for key ID unused-key-ec")));
  } finally {
    rmSync(directory, { recursive: true, force: true });
    rmSync(directory + ".trusted-keyring.json", { force: true });
  }
});
