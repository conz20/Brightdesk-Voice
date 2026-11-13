import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const SCRIPT_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const MANIFEST_PATH = path.resolve(
  SCRIPT_DIRECTORY,
  "../data/sherpa-onnx-2.0.1-native-archives.json",
);
const READ_BUFFER_BYTES = 1024 * 1024;

function fail(message) {
  throw new Error(message);
}

function regularFileSnapshot(stats) {
  return {
    dev: stats.dev,
    ino: stats.ino,
    size: stats.size,
    mtimeNs: stats.mtimeNs,
    ctimeNs: stats.ctimeNs,
    mode: stats.mode,
  };
}

function sameSnapshot(left, right) {
  const a = regularFileSnapshot(left);
  const b = regularFileSnapshot(right);
  return Object.keys(a).every((key) => a[key] === b[key]);
}

function validateManifestAsset(asset) {
  if (!asset || typeof asset !== "object") {
    fail("reviewed archive metadata is missing for this target");
  }
  if (
    typeof asset.file !== "string" ||
    !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(asset.file) ||
    asset.file === "." ||
    asset.file === ".."
  ) {
    fail("invalid archive filename in manifest");
  }
  if (!Number.isSafeInteger(asset.size_bytes) || asset.size_bytes <= 0) {
    fail("invalid archive size in manifest");
  }
  if (typeof asset.sha256 !== "string" || !/^[a-f0-9]{64}$/.test(asset.sha256)) {
    fail("invalid SHA-256 in manifest");
  }
}

/**
 * Verify one already-provisioned Sherpa native-library archive.
 *
 * This function performs no download, extraction, or installation. It accepts
 * only a target explicitly present in the reviewed metadata and hashes the
 * opened file descriptor, not a second path-based read.
 */
export function verifyNativeArchive({ target, archiveDir, manifest }) {
  if (typeof target !== "string" || !manifest?.assets?.[target]) {
    fail("unsupported or unreviewed target: " + String(target ?? "(missing)"));
  }
  if (
    manifest.runtime !== "sherpa-onnx" ||
    manifest.version !== "2.0.1" ||
    manifest.linkage !== "shared"
  ) {
    fail("native archive manifest must identify Sherpa-ONNX 2.0.1 shared libraries");
  }
  if (typeof archiveDir !== "string" || archiveDir.trim() === "") {
    fail("SHERPA_ONNX_ARCHIVE_DIR must point to an existing pre-provisioned directory");
  }

  const asset = manifest.assets[target];
  validateManifestAsset(asset);

  let directoryInfo;
  let resolvedDirectory;
  try {
    directoryInfo = fs.lstatSync(archiveDir, { bigint: true });
    if (directoryInfo.isSymbolicLink() || !directoryInfo.isDirectory()) {
      fail("SHERPA_ONNX_ARCHIVE_DIR must be a real directory, not a symbolic link");
    }
    resolvedDirectory = fs.realpathSync(archiveDir);
  } catch (error) {
    if (
      error instanceof Error &&
      error.message.startsWith("SHERPA_ONNX_ARCHIVE_DIR")
    ) {
      throw error;
    }
    fail("SHERPA_ONNX_ARCHIVE_DIR must point to an existing pre-provisioned directory");
  }

  const archivePath = path.join(resolvedDirectory, asset.file);
  let pathBeforeOpen;
  try {
    pathBeforeOpen = fs.lstatSync(archivePath, { bigint: true });
  } catch {
    fail("archive is missing or cannot be inspected; network downloads are not attempted");
  }
  if (pathBeforeOpen.isSymbolicLink() || !pathBeforeOpen.isFile()) {
    fail("archive must be a regular file, not a symbolic link or directory");
  }
  if (pathBeforeOpen.size !== BigInt(asset.size_bytes)) {
    fail("archive size does not match the reviewed release metadata");
  }

  const noFollow =
    process.platform === "win32" ? 0 : (fs.constants.O_NOFOLLOW ?? 0);
  const nonBlocking =
    process.platform === "win32" ? 0 : (fs.constants.O_NONBLOCK ?? 0);
  let descriptor;
  try {
    // The file may be replaced after lstat. O_NONBLOCK prevents a raced FIFO
    // from hanging the verifier before fstat can reject the non-regular file.
    descriptor = fs.openSync(
      archivePath,
      fs.constants.O_RDONLY | noFollow | nonBlocking,
    );
  } catch {
    fail("archive could not be opened safely");
  }

  try {
    const openedBefore = fs.fstatSync(descriptor, { bigint: true });
    if (!openedBefore.isFile() || !sameSnapshot(pathBeforeOpen, openedBefore)) {
      fail("archive changed or was replaced before verification");
    }

    const digest = crypto.createHash("sha256");
    const buffer = Buffer.allocUnsafe(READ_BUFFER_BYTES);
    let bytesRead = 0n;
    while (true) {
      const count = fs.readSync(descriptor, buffer, 0, buffer.length, null);
      if (count === 0) break;
      digest.update(buffer.subarray(0, count));
      bytesRead += BigInt(count);
    }

    const openedAfter = fs.fstatSync(descriptor, { bigint: true });
    let pathAfterRead;
    try {
      pathAfterRead = fs.lstatSync(archivePath, { bigint: true });
    } catch {
      fail("archive path changed during verification");
    }
    if (
      !openedAfter.isFile() ||
      pathAfterRead.isSymbolicLink() ||
      !pathAfterRead.isFile() ||
      !sameSnapshot(openedBefore, openedAfter) ||
      !sameSnapshot(openedAfter, pathAfterRead)
    ) {
      fail("archive changed or was replaced during verification");
    }
    if (bytesRead !== BigInt(asset.size_bytes) || bytesRead !== openedBefore.size) {
      fail("archive byte count does not match the reviewed release metadata");
    }

    const actualDigest = digest.digest();
    const expectedDigest = Buffer.from(asset.sha256, "hex");
    if (!crypto.timingSafeEqual(actualDigest, expectedDigest)) {
      fail("archive SHA-256 does not match the reviewed release digest");
    }

    return {
      target,
      file: asset.file,
      sizeBytes: Number(bytesRead),
      sha256: actualDigest.toString("hex"),
    };
  } finally {
    fs.closeSync(descriptor);
  }
}

export function parseTargetArgs(args) {
  if (!Array.isArray(args)) {
    fail("Usage: node scripts/verify-sherpa-native-archive.mjs --target <Rust-target-triple>");
  }
  if (
    args.some(
      (argument) =>
        typeof argument === "string" &&
        argument.startsWith("-") &&
        argument !== "--target",
    )
  ) {
    fail("unknown argument; this verifier never accepts download or extraction options");
  }
  if (args.filter((argument) => argument === "--target").length > 1) {
    fail("provide exactly one --target argument");
  }
  if (args.length !== 2 || args[0] !== "--target") {
    fail("Usage: node scripts/verify-sherpa-native-archive.mjs --target <Rust-target-triple>");
  }
  if (typeof args[1] !== "string" || args[1].trim() === "") {
    fail("provide exactly one --target argument followed by a target triple");
  }
  return { target: args[1] };
}

export function loadNativeArchiveManifest() {
  try {
    return JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8"));
  } catch {
    fail("reviewed native archive manifest is missing or invalid JSON");
  }
}

function isDirectExecution() {
  if (!process.argv[1]) return false;
  return import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
}

if (isDirectExecution()) {
  try {
    const { target } = parseTargetArgs(process.argv.slice(2));
    const result = verifyNativeArchive({
      target,
      archiveDir: process.env.SHERPA_ONNX_ARCHIVE_DIR,
      manifest: loadNativeArchiveManifest(),
    });
    process.stdout.write(
      "Verified Sherpa-ONNX 2.0.1 shared archive for " +
        result.target +
        ": " +
        result.sizeBytes +
        " bytes, SHA-256 " +
        result.sha256 +
        "\n",
    );
  } catch (error) {
    process.stderr.write(
      "Sherpa native archive verification failed: " +
        error.message +
        "\n",
    );
    process.exitCode = 1;
  }
}
