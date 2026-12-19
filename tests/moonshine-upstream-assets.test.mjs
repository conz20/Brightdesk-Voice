import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  crc32c,
  crc32cBase64Encodings,
  validateArchiveMemberPaths,
} from "../scripts/verify-moonshine-upstream-assets.mjs";

const manifestPath = new URL("../data/moonshine-voice-v0.1.6-assets.json", import.meta.url);

test("CRC32C uses the standard Castagnoli check vector", () => {
  assert.equal(crc32c(Buffer.from("123456789", "ascii")), 0xe3069283);
});

test("CRC32C helper emits both common base64 byte orders", () => {
  const values = crc32cBase64Encodings(0xe3069283);
  assert.equal(values.bigEndian, "4waSgw==");
  assert.equal(values.littleEndian, "g5IG4w==");
});

test("archive member validation rejects absolute and parent traversal paths", () => {
  assert.throws(() => validateArchiveMemberPaths(["/etc/passwd"]), /absolute path/);
  assert.throws(() => validateArchiveMemberPaths(["root/..\\\\outside"]), /parent-directory traversal/);
  assert.throws(() => validateArchiveMemberPaths(["C:\\\\Windows\\\\system.ini"]), /absolute path/);
  assert.doesNotThrow(() => validateArchiveMemberPaths([
    "moonshine-voice/include/moonshine-c-api.h",
    "moonshine-voice/lib/libmoonshine.so",
  ]));
});

test("pinned runtime archives match the official upstream release and target set", async () => {
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  assert.equal(manifest.upstream.release, "v0.1.6");
  assert.equal(manifest.upstream.commit, "d8d8fa29d05ca67441a7719e70099f9f48917a93");
  assert.deepEqual(
    manifest.runtimeArchives.map((runtime) => runtime.platform).sort(),
    ["linux-x86_64", "macos-arm64", "windows-x86_64"],
  );
  for (const runtime of manifest.runtimeArchives) {
    assert.match(runtime.sha256, /^[a-f0-9]{64}$/);
    assert.match(runtime.url, /releases\/download\/v0\.1\.6\/moonshine-voice-/);
    assert.ok(runtime.sizeBytes > 1_000_000);
    assert.ok(runtime.expectedLibraryFiles.length > 0);
  }
  assert.deepEqual(
    manifest.runtimeArchives.find((runtime) => runtime.platform === "windows-x86_64").expectedLibraryFiles,
    [
      "lib/bin-tokenizer.lib",
      "lib/moonshine-utils.lib",
      "lib/moonshine.lib",
      "lib/onnxruntime.dll",
      "lib/onnxruntime.lib",
      "lib/ort-utils.lib",
    ],
  );
});

test("Tiny English streaming model manifest matches the upstream required component list", async () => {
  const manifest = JSON.parse(await readFile(manifestPath, "utf8"));
  assert.equal(manifest.model.architecture, 2);
  assert.equal(manifest.model.language, "en");
  assert.equal(manifest.model.quantizationDirectory, "quantized_26_11_02");
  assert.equal(manifest.model.license, "MIT");
  assert.deepEqual(
    manifest.model.files.map((file) => file.name).sort(),
    [
      "adapter.ort",
      "cross_kv.ort",
      "decoder_kv.ort",
      "encoder.ort",
      "frontend.model.ort",
      "frontend.weights.ort",
      "streaming_config.json",
      "tokenizer.bin",
    ].sort(),
  );
  for (const file of manifest.model.files) {
    assert.ok(Number.isInteger(file.sizeBytes) && file.sizeBytes > 0);
    assert.match(file.sha256, /^[a-f0-9]{64}$/);
    assert.match(file.upstreamCrc32cBase64, /^[A-Za-z0-9+/]{4,}={0,2}$/);
  }
});
