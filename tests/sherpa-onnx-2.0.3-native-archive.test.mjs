import test from "node:test";
import { execFileSync, spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import {
  loadNativeArchiveManifest,
  parseArchiveArgs,
  verifyNativeArchive,
} from "../scripts/verify-sherpa-onnx-2.0.3-native-archive.mjs";

const TARGET = "x86_64-unknown-linux-gnu";
const LINKAGE = "static";

function createFixture({ linkage = LINKAGE } = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-sherpa-203-"));
  const bytes = Buffer.from("pre-provisioned Sherpa-ONNX 2.0.3 native archive fixture");
  const manifest = loadNativeArchiveManifest();
  const file = manifest.assets[TARGET][linkage].file;
  fs.writeFileSync(path.join(root, file), bytes, { flag: "wx" });
  manifest.assets[TARGET][linkage] = {
    file,
    size_bytes: bytes.length,
    sha256: crypto.createHash("sha256").update(bytes).digest("hex"),
  };
  return {
    root,
    bytes,
    file,
    manifest,
    cleanup() { fs.rmSync(root, { recursive: true, force: true }); },
  };
}

test("verifies a pre-provisioned 2.0.3 archive against exact target, linkage, size and digest", () => {
  const fixture = createFixture();
  try {
    const result = verifyNativeArchive({
      target: TARGET,
      linkage: LINKAGE,
      archiveDir: fixture.root,
      manifest: fixture.manifest,
    });
    assert.deepEqual(result, {
      target: TARGET,
      linkage: LINKAGE,
      file: fixture.file,
      sizeBytes: fixture.bytes.length,
      sha256: fixture.manifest.assets[TARGET][LINKAGE].sha256,
      verification: "bytes_match_upstream_published_digest",
      runtimeAdmissionStatus: "not_admitted",
      licenceReviewStatus: "not_reviewed",
      redistributionApproved: false,
    });
  } finally {
    fixture.cleanup();
  }
});

test("verifies a shared archive when shared linkage is explicitly selected", () => {
  const fixture = createFixture({ linkage: "shared" });
  try {
    const result = verifyNativeArchive({
      target: TARGET,
      linkage: "shared",
      archiveDir: fixture.root,
      manifest: fixture.manifest,
    });
    assert.equal(result.linkage, "shared");
  } finally {
    fixture.cleanup();
  }
});

test("rejects a manifest that adds an unreviewed target or drops a linkage candidate", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets["x86_64-unknown-freebsd"] = {
      static: { ...fixture.manifest.assets[TARGET][LINKAGE] },
      shared: { ...fixture.manifest.assets[TARGET][LINKAGE] },
    };
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /exactly the six reviewed desktop targets/i,
    );

    delete fixture.manifest.assets["x86_64-unknown-freebsd"];
    delete fixture.manifest.assets[TARGET].shared;
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /both static and shared metadata/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects a filename assigned to the wrong platform or linkage", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET][LINKAGE].file =
      fixture.manifest.assets["x86_64-pc-windows-msvc"].static.file;
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        linkage: LINKAGE,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /filename does not match the reviewed target and linkage/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects an unreviewed Rust target", () => {
  const fixture = createFixture();
  try {
    assert.throws(
      () => verifyNativeArchive({ target: "x86_64-unknown-freebsd", linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /unsupported or unreviewed target/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects an unreviewed linkage for a known target", () => {
  const fixture = createFixture();
  try {
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: "gpu", archiveDir: fixture.root, manifest: fixture.manifest }),
      /unsupported or unreviewed linkage/i,
    );
  } finally { fixture.cleanup(); }
});

test("requires an explicit pre-provisioned archive directory", () => {
  const fixture = createFixture();
  try {
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: "", manifest: fixture.manifest }),
      /SHERPA_ONNX_ARCHIVE_DIR/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects a missing archive and never attempts a download", () => {
  const fixture = createFixture();
  try {
    fs.unlinkSync(path.join(fixture.root, fixture.file));
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /archive is missing or cannot be inspected/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects a symbolic-link archive directory", (t) => {
  if (process.platform === "win32") { t.skip("symbolic-link creation may require elevated Windows privileges"); return; }
  const fixture = createFixture();
  const linkRoot = fixture.root + "-link";
  try {
    fs.symlinkSync(fixture.root, linkRoot, "dir");
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: linkRoot, manifest: fixture.manifest }),
      /SHERPA_ONNX_ARCHIVE_DIR must be a real directory/i,
    );
  } finally { try { fs.unlinkSync(linkRoot); } catch {} fixture.cleanup(); }
});

test("rejects a symbolic-link archive file", (t) => {
  if (process.platform === "win32") { t.skip("symbolic-link creation may require elevated Windows privileges"); return; }
  const fixture = createFixture();
  try {
    const original = path.join(fixture.root, fixture.file);
    const outside = path.join(fixture.root, "outside.bin");
    fs.renameSync(original, outside);
    fs.symlinkSync(outside, original);
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /must be a regular file, not a symbolic link/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects a directory where an archive file is expected", () => {
  const fixture = createFixture();
  try {
    fs.unlinkSync(path.join(fixture.root, fixture.file));
    fs.mkdirSync(path.join(fixture.root, fixture.file));
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /must be a regular file, not a symbolic link/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects an archive whose byte size differs from release metadata", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET][LINKAGE].size_bytes += 1;
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /archive size does not match the published release metadata/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects an archive whose SHA-256 differs from the published release digest", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET][LINKAGE].sha256 = "0".repeat(64);
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /archive SHA-256 does not match the published release digest/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects a manifest filename that could escape the archive directory", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET][LINKAGE].file = "../outside.tar.bz2";
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /invalid archive filename in manifest/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects a manifest that misstates its release or digest provenance", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.version = "2.0.1";
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /must identify Sherpa-ONNX 2.0.3 archive metadata/i,
    );
    fixture.manifest.version = "2.0.3";
    fixture.manifest.digest_status = "independently_verified";
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /must identify Sherpa-ONNX 2.0.3 archive metadata/i,
    );
  } finally { fixture.cleanup(); }
});

test("rejects malformed digest and size metadata", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET][LINKAGE].sha256 = "not-a-sha256";
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /invalid SHA-256 in manifest/i,
    );
    fixture.manifest.assets[TARGET][LINKAGE].sha256 = "0".repeat(64);
    fixture.manifest.assets[TARGET][LINKAGE].size_bytes = Number.MAX_SAFE_INTEGER + 1;
    assert.throws(
      () => verifyNativeArchive({ target: TARGET, linkage: LINKAGE, archiveDir: fixture.root, manifest: fixture.manifest }),
      /invalid archive size in manifest/i,
    );
  } finally { fixture.cleanup(); }
});

test("accepts exact target and linkage command-line arguments", () => {
  assert.deepEqual(parseArchiveArgs(["--target", "aarch64-apple-darwin", "--linkage", "shared"]), {
    target: "aarch64-apple-darwin",
    linkage: "shared",
  });
  assert.deepEqual(parseArchiveArgs(["--linkage", "static", "--target", "x86_64-pc-windows-msvc"]), {
    target: "x86_64-pc-windows-msvc",
    linkage: "static",
  });
});

test("rejects missing, duplicate or unknown command-line arguments", () => {
  assert.throws(() => parseArchiveArgs([]), /usage:/i);
  assert.throws(() => parseArchiveArgs(["--target", TARGET, "--target", TARGET, "--linkage", LINKAGE]), /exactly one --target/i);
  assert.throws(() => parseArchiveArgs(["--target", TARGET, "--linkage", LINKAGE, "--download"]), /unknown argument/i);
});

test("the checked-in 2.0.3 manifest records six targets and both linkage candidates without granting approval", () => {
  const manifest = loadNativeArchiveManifest();
  assert.equal(manifest.runtime, "sherpa-onnx");
  assert.equal(manifest.version, "2.0.3");
  assert.equal(manifest.digest_status, "upstream_metadata_only_not_independently_recalculated");
  assert.equal(manifest.runtime_admission_status, "not_admitted");
  assert.equal(manifest.redistribution_approved, false);
  assert.deepEqual(Object.keys(manifest.assets).sort(), [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
  ]);
  for (const target of Object.keys(manifest.assets)) {
    assert.deepEqual(Object.keys(manifest.assets[target]).sort(), ["shared", "static"]);
    for (const linkage of ["static", "shared"]) {
      const asset = manifest.assets[target][linkage];
      assert.match(asset.file, /^sherpa-onnx-v2\.0\.3-/);
      assert.match(asset.sha256, /^[a-f0-9]{64}$/);
      assert.ok(Number.isSafeInteger(asset.size_bytes) && asset.size_bytes > 0);
    }
  }
});

test("does not block if an archive path is replaced by a FIFO between inspection and open", (t) => {
  if (process.platform === "win32") { t.skip("POSIX FIFO test"); return; }
  const fixture = createFixture();
  const fifoPath = path.join(fixture.root, "replacement.fifo");
  const parkedPath = path.join(fixture.root, "original-archive.bin");
  try {
    try { execFileSync("mkfifo", [fifoPath]); }
    catch { t.skip("mkfifo is unavailable on this host"); return; }
    const moduleUrl = new URL("../scripts/verify-sherpa-onnx-2.0.3-native-archive.mjs", import.meta.url).href;
    const childSource = [
      "import fs from 'node:fs';",
      "import path from 'node:path';",
      "import { verifyNativeArchive } from " + JSON.stringify(moduleUrl) + ";",
      "const [archiveDir, filename, fifoFilename, parkedFilename, manifestJson] = process.argv.slice(1);",
      "const archive = path.join(archiveDir, filename);",
      "const fifo = path.join(archiveDir, fifoFilename);",
      "const parked = path.join(archiveDir, parkedFilename);",
      "const originalOpen = fs.openSync;",
      "fs.openSync = function (candidate, flags, ...rest) { if (candidate === archive) { fs.renameSync(archive, parked); fs.renameSync(fifo, archive); } return originalOpen.call(fs, candidate, flags, ...rest); };",
      "try { verifyNativeArchive({ target: " + JSON.stringify(TARGET) + ", linkage: " + JSON.stringify(LINKAGE) + ", archiveDir, manifest: JSON.parse(manifestJson) }); process.exitCode = 2; }",
      "catch (error) { if (error.message.includes('changed or was replaced')) process.exitCode = 0; else { process.stderr.write(error.stack + '\\n'); process.exitCode = 3; } }",
      "finally { fs.openSync = originalOpen; }"
    ].join("\n");
    const child = spawnSync(process.execPath, ["--input-type=module", "-e", childSource, fixture.root, fixture.file, path.basename(fifoPath), path.basename(parkedPath), JSON.stringify(fixture.manifest)], { encoding: "utf8", timeout: 2500 });
    assert.notEqual(child.error?.code, "ETIMEDOUT", "opening a swapped FIFO must not block");
    assert.equal(child.status, 0, child.stderr || "expected the replaced FIFO to be rejected");
  } finally { fixture.cleanup(); }
});
