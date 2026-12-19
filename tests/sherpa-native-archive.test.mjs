import test from "node:test";
import { execFileSync, spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import {
  loadNativeArchiveManifest,
  parseTargetArgs,
  verifyNativeArchive,
} from "../scripts/verify-sherpa-native-archive.mjs";

const TARGET = "test-unknown-linux-gnu";

function createFixture() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-sherpa-archive-"));
  const bytes = Buffer.from("pre-provisioned sherpa native archive fixture");
  const file = "sherpa-test-shared-lib.tar.bz2";
  fs.writeFileSync(path.join(root, file), bytes, { flag: "wx" });
  const manifest = {
    runtime: "sherpa-onnx",
    version: "2.0.1",
    linkage: "shared",
    assets: {
      [TARGET]: {
        file,
        size_bytes: bytes.length,
        sha256: crypto.createHash("sha256").update(bytes).digest("hex"),
      },
    },
  };
  return {
    root, bytes, file, manifest,
    cleanup() { fs.rmSync(root, { recursive: true, force: true }); },
  };
}

test("verifies a pre-provisioned archive against the exact target size and SHA-256", () => {
  const fixture = createFixture();
  try {
    const result = verifyNativeArchive({
      target: TARGET,
      archiveDir: fixture.root,
      manifest: fixture.manifest,
    });
    assert.deepEqual(result, {
      target: TARGET,
      file: fixture.file,
      sizeBytes: fixture.bytes.length,
      sha256: fixture.manifest.assets[TARGET].sha256,
    });
  } finally {
    fixture.cleanup();
  }
});

test("rejects a target that is not present in the reviewed manifest", () => {
  const fixture = createFixture();
  try {
    assert.throws(
      () => verifyNativeArchive({
        target: "x86_64-unknown-freebsd",
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /unsupported or unreviewed target/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("requires an explicit pre-provisioned archive directory", () => {
  const fixture = createFixture();
  try {
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: "",
        manifest: fixture.manifest,
      }),
      /SHERPA_ONNX_ARCHIVE_DIR/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects a missing archive rather than attempting a download", () => {
  const fixture = createFixture();
  try {
    fs.unlinkSync(path.join(fixture.root, fixture.file));
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /archive is missing or cannot be inspected/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects a symbolic-link archive", (t) => {
  if (process.platform === "win32") {
    t.skip("symbolic-link creation may require elevated Windows privileges");
    return;
  }
  const fixture = createFixture();
  try {
    const outside = path.join(fixture.root, "outside.bin");
    const link = path.join(fixture.root, fixture.file);
    fs.renameSync(link, outside);
    fs.symlinkSync(outside, link);
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /must be a regular file, not a symbolic link/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects a directory where an archive file is expected", () => {
  const fixture = createFixture();
  try {
    fs.unlinkSync(path.join(fixture.root, fixture.file));
    fs.mkdirSync(path.join(fixture.root, fixture.file));
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /must be a regular file, not a symbolic link/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects an archive whose byte size differs from the release metadata", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET].size_bytes += 1;
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /archive size does not match the reviewed release metadata/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects an archive whose SHA-256 differs from the reviewed release digest", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET].sha256 = "0".repeat(64);
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /archive SHA-256 does not match the reviewed release digest/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects a manifest filename that could escape the archive directory", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET].file = "../outside.tar.bz2";
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /invalid archive filename in manifest/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("rejects malformed release metadata", () => {
  const fixture = createFixture();
  try {
    fixture.manifest.assets[TARGET].sha256 = "not-a-sha256";
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: fixture.root,
        manifest: fixture.manifest,
      }),
      /invalid SHA-256 in manifest/i,
    );
  } finally {
    fixture.cleanup();
  }
});

test("accepts the exact documented target argument", () => {
  assert.deepEqual(parseTargetArgs(["--target", "aarch64-apple-darwin"]), {
    target: "aarch64-apple-darwin",
  });
});

test("rejects missing, duplicate, or unknown command-line arguments", () => {
  assert.throws(() => parseTargetArgs([]), /usage:/i);
  assert.throws(
    () => parseTargetArgs(["--target", "aarch64-apple-darwin", "--target", "x86_64-apple-darwin"]),
    /exactly one --target/i,
  );
  assert.throws(
    () => parseTargetArgs(["--target", "aarch64-apple-darwin", "--download"]),
    /unknown argument/i,
  );
});

test("the checked-in release manifest is pinned to the six reviewed desktop targets", () => {
  const manifest = loadNativeArchiveManifest();
  assert.equal(manifest.runtime, "sherpa-onnx");
  assert.equal(manifest.version, "2.0.1");
  assert.equal(manifest.linkage, "shared");
  assert.deepEqual(Object.keys(manifest.assets).sort(), [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
  ]);
  for (const asset of Object.values(manifest.assets)) {
    assert.match(asset.sha256, /^[a-f0-9]{64}$/);
    assert.ok(Number.isSafeInteger(asset.size_bytes) && asset.size_bytes > 0);
  }
});

test("rejects a symbolic-link archive directory", (t) => {
  if (process.platform === "win32") {
    t.skip("symbolic-link creation may require elevated Windows privileges");
    return;
  }
  const fixture = createFixture();
  const linkRoot = fixture.root + "-link";
  try {
    fs.symlinkSync(fixture.root, linkRoot, "dir");
    assert.throws(
      () => verifyNativeArchive({
        target: TARGET,
        archiveDir: linkRoot,
        manifest: fixture.manifest,
      }),
      /SHERPA_ONNX_ARCHIVE_DIR must be a real directory/i,
    );
  } finally {
    try { fs.unlinkSync(linkRoot); } catch {}
    fixture.cleanup();
  }
});


test("does not block if an archive path is replaced by a FIFO between inspection and open", (t) => {
  if (process.platform === "win32") {
    t.skip("POSIX FIFO test");
    return;
  }
  const fixture = createFixture();
  const fifoPath = path.join(fixture.root, "replacement.fifo");
  const parkedPath = path.join(fixture.root, "original-archive.bin");
  try {
    try { execFileSync("mkfifo", [fifoPath]); }
    catch { t.skip("mkfifo is unavailable on this host"); return; }
    const moduleUrl = new URL("../scripts/verify-sherpa-native-archive.mjs", import.meta.url).href;
    const childSource = [
      "import fs from 'node:fs';",
      "import path from 'node:path';",
      `import { verifyNativeArchive } from ${JSON.stringify(moduleUrl)};`,
      "const [archiveDir, filename, fifoFilename, parkedFilename, manifestJson] = process.argv.slice(1);",
      "const realArchiveDir = fs.realpathSync(archiveDir);",
      "const archive = path.join(realArchiveDir, filename);",
      "const fifo = path.join(realArchiveDir, fifoFilename);",
      "const parked = path.join(realArchiveDir, parkedFilename);",
      "const originalOpen = fs.openSync;",
      "fs.openSync = function (candidate, flags, ...rest) { if (candidate === archive) { fs.renameSync(archive, parked); fs.renameSync(fifo, archive); } return originalOpen.call(fs, candidate, flags, ...rest); };",
      "try { verifyNativeArchive({ target: " + JSON.stringify(TARGET) + ", archiveDir, manifest: JSON.parse(manifestJson) }); process.exitCode = 2; }",
      "catch (error) { if (error.message.includes('changed or was replaced')) process.exitCode = 0; else { process.stderr.write(error.stack + '\\n'); process.exitCode = 3; } }",
      "finally { fs.openSync = originalOpen; }"
    ].join("\n");
    const child = spawnSync(process.execPath, ["--input-type=module", "-e", childSource, fixture.root, fixture.file, path.basename(fifoPath), path.basename(parkedPath), JSON.stringify(fixture.manifest)], { encoding: "utf8", timeout: 2500 });
    assert.notEqual(child.error?.code, "ETIMEDOUT", "opening a swapped FIFO must not block");
    assert.equal(child.status, 0, child.stderr || "expected the changed FIFO to be rejected");
  } finally { fixture.cleanup(); }
});
