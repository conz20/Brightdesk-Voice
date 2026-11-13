import test from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

import {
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
    root,
    bytes,
    file,
    manifest,
    cleanup() {
      fs.rmSync(root, { recursive: true, force: true });
    },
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
    const asset = fixture.manifest.assets[TARGET];
    asset.size_bytes += 1;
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
