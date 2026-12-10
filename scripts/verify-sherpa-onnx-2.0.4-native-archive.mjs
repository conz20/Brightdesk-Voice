import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const SCRIPT_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const MANIFEST_PATH = path.resolve(
  SCRIPT_DIRECTORY,
  "../data/sherpa-onnx-2.0.4-native-archives.json",
);
const READ_BUFFER_BYTES = 1024 * 1024;
const RELEASE_URL = "https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4";
const DIGEST_SOURCE = "GitHub Releases API asset digest (sha256)";
const UPSTREAM_DIGEST_STATUS = "upstream_metadata_only_not_independently_recalculated";
const EXPECTED_ARCHIVE_FILES = Object.freeze({
  "x86_64-unknown-linux-gnu": {
    static: "sherpa-onnx-v2.0.4-linux-x64-static-lib.tar.bz2",
    shared: "sherpa-onnx-v2.0.4-linux-x64-shared-lib.tar.bz2",
  },
  "aarch64-unknown-linux-gnu": {
    static: "sherpa-onnx-v2.0.4-linux-aarch64-static-lib.tar.bz2",
    shared: "sherpa-onnx-v2.0.4-linux-aarch64-shared-cpu-lib.tar.bz2",
  },
  "x86_64-apple-darwin": {
    static: "sherpa-onnx-v2.0.4-osx-x64-static-lib.tar.bz2",
    shared: "sherpa-onnx-v2.0.4-osx-x64-shared-lib.tar.bz2",
  },
  "aarch64-apple-darwin": {
    static: "sherpa-onnx-v2.0.4-osx-arm64-static-lib.tar.bz2",
    shared: "sherpa-onnx-v2.0.4-osx-arm64-shared-lib.tar.bz2",
  },
  "x86_64-pc-windows-msvc": {
    static: "sherpa-onnx-v2.0.4-win-x64-static-MT-Release-lib.tar.bz2",
    shared: "sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-lib.tar.bz2",
  },
  "aarch64-pc-windows-msvc": {
    static: "sherpa-onnx-v2.0.4-win-arm64-static-MT-Release-lib.tar.bz2",
    shared: "sherpa-onnx-v2.0.4-win-arm64-shared-MT-Release-lib.tar.bz2",
  },
});

function fail(message) {
  throw new Error(message);
}

function fileSnapshot(stats) {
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
  const before = fileSnapshot(left);
  const after = fileSnapshot(right);
  return Object.keys(before).every((key) => before[key] === after[key]);
}

function validateManifest(manifest) {
  if (
    !manifest ||
    typeof manifest !== "object" ||
    manifest.schema_version !== "1.0.0" ||
    manifest.runtime !== "sherpa-onnx" ||
    manifest.version !== "2.0.4" ||
    manifest.release_url !== RELEASE_URL ||
    manifest.digest_source !== DIGEST_SOURCE ||
    manifest.digest_status !== UPSTREAM_DIGEST_STATUS ||
    !manifest.assets ||
    typeof manifest.assets !== "object" ||
    Array.isArray(manifest.assets)
  ) {
    fail("manifest must identify Sherpa-ONNX 2.0.4 archive metadata and release provenance");
  }
  if (manifest.digest_status === UPSTREAM_DIGEST_STATUS && manifest.tag_commit !== "4d40f91e0ddedf4bc7937aee5a2ca5862785a745") {
    fail("upstream-metadata-only digest status requires the reviewed immutable v2.0.4 tag commit");
  }

  const expectedTargets = [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
  ];
  const actualTargets = Object.keys(manifest.assets).sort();
  if (actualTargets.length !== expectedTargets.length || actualTargets.some((target, index) => target !== expectedTargets[index])) {
    fail("manifest must contain exactly the six reviewed desktop targets");
  }
  for (const target of expectedTargets) {
    const targetAssets = manifest.assets[target];
    if (!targetAssets || typeof targetAssets !== "object" || Array.isArray(targetAssets)) {
      fail("manifest must include both static and shared metadata for every reviewed target");
    }
    const linkages = Object.keys(targetAssets).sort();
    if (linkages.length !== 2 || linkages[0] !== "shared" || linkages[1] !== "static") {
      fail("manifest must include both static and shared metadata for every reviewed target");
    }
    for (const linkage of ["static", "shared"]) {
      const asset = targetAssets[linkage];
      validateManifestAsset(asset);
      if (asset.file !== EXPECTED_ARCHIVE_FILES[target][linkage]) {
        fail("archive filename does not match the reviewed target and linkage");
      }
    }
  }
}

function validateManifestAsset(asset) {
  if (!asset || typeof asset !== "object" || Array.isArray(asset)) {
    fail("reviewed archive metadata is missing for this target and linkage");
  }
  if (
    typeof asset.file !== "string" ||
    !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(asset.file) ||
    asset.file === "." ||
    asset.file === ".." ||
    !asset.file.startsWith("sherpa-onnx-v2.0.4-") ||
    !asset.file.endsWith(".tar.bz2")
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
 * Verify one already-provisioned Sherpa-ONNX 2.0.4 native-library archive.
 *
 * This performs no download, extraction, installation, or network access. It
 * hashes the opened file descriptor and compares the bytes with the manifest.
 * A match proves byte integrity against the recorded digest only; it does not
 * authenticate GitHub metadata, approve licensing, or admit the runtime.
 */
export function verifyNativeArchive({ target, linkage, archiveDir, manifest }) {
  validateManifest(manifest);

  if (typeof target !== "string" || !Object.hasOwn(manifest.assets, target)) {
    fail("unsupported or unreviewed target: " + String(target ?? "(missing)"));
  }
  if (linkage !== "static" && linkage !== "shared") {
    fail("unsupported or unreviewed linkage: " + String(linkage ?? "(missing)"));
  }
  const targetAssets = manifest.assets[target];
  if (!targetAssets || typeof targetAssets !== "object" || !Object.hasOwn(targetAssets, linkage)) {
    fail("unsupported or unreviewed linkage for this target");
  }
  if (typeof archiveDir !== "string" || archiveDir.trim() === "") {
    fail("SHERPA_ONNX_ARCHIVE_DIR must point to an existing pre-provisioned directory");
  }

  const asset = targetAssets[linkage];
  validateManifestAsset(asset);

  let resolvedDirectory;
  try {
    const directoryInfo = fs.lstatSync(archiveDir, { bigint: true });
    if (directoryInfo.isSymbolicLink() || !directoryInfo.isDirectory()) {
      fail("SHERPA_ONNX_ARCHIVE_DIR must be a real directory, not a symbolic link");
    }
    resolvedDirectory = fs.realpathSync(archiveDir);
  } catch (error) {
    if (error instanceof Error && error.message.startsWith("SHERPA_ONNX_ARCHIVE_DIR")) {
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
    fail("archive size does not match the published release metadata");
  }

  const noFollow = process.platform === "win32" ? 0 : (fs.constants.O_NOFOLLOW ?? 0);
  const nonBlocking = process.platform === "win32" ? 0 : (fs.constants.O_NONBLOCK ?? 0);
  let descriptor;
  try {
    descriptor = fs.openSync(archivePath, fs.constants.O_RDONLY | noFollow | nonBlocking);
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
      fail("archive byte count does not match the published release metadata");
    }

    const actualDigest = digest.digest();
    const expectedDigest = Buffer.from(asset.sha256, "hex");
    if (!crypto.timingSafeEqual(actualDigest, expectedDigest)) {
      fail("archive SHA-256 does not match the published release digest");
    }

    return {
      target,
      linkage,
      file: asset.file,
      sizeBytes: Number(bytesRead),
      sha256: actualDigest.toString("hex"),
      verification: "bytes_match_upstream_published_digest",
      runtimeAdmissionStatus: manifest.runtime_admission_status,
      licenceReviewStatus: manifest.licence_review_status,
      redistributionApproved: manifest.redistribution_approved === true,
    };
  } finally {
    fs.closeSync(descriptor);
  }
}

export function parseArchiveArgs(args) {
  if (!Array.isArray(args)) {
    fail("Usage: node scripts/verify-sherpa-onnx-2.0.4-native-archive.mjs --target <Rust-target-triple> --linkage <static|shared>");
  }
  if (args.some((argument) => typeof argument === "string" && argument.startsWith("-") && !["--target", "--linkage"].includes(argument))) {
    fail("unknown argument; this verifier never accepts download or extraction options");
  }
  for (const option of ["--target", "--linkage"]) {
    if (args.filter((argument) => argument === option).length > 1) {
      fail("provide exactly one " + option + " argument");
    }
  }
  if (args.length !== 4 || !args.includes("--target") || !args.includes("--linkage")) {
    fail("Usage: node scripts/verify-sherpa-onnx-2.0.4-native-archive.mjs --target <Rust-target-triple> --linkage <static|shared>");
  }
  const targetIndex = args.indexOf("--target");
  const linkageIndex = args.indexOf("--linkage");
  const target = args[targetIndex + 1];
  const linkage = args[linkageIndex + 1];
  if (typeof target !== "string" || target.trim() === "") {
    fail("provide exactly one --target argument followed by a target triple");
  }
  if (typeof linkage !== "string" || !["static", "shared"].includes(linkage)) {
    fail("provide exactly one --linkage argument followed by static or shared");
  }
  if (targetIndex + 1 === linkageIndex || linkageIndex + 1 === targetIndex) {
    fail("each option must be followed by its value");
  }
  return { target, linkage };
}

export function loadNativeArchiveManifest() {
  try {
    return JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8"));
  } catch {
    fail("Sherpa-ONNX 2.0.4 native archive manifest is missing or invalid JSON");
  }
}

function isDirectExecution() {
  if (!process.argv[1]) return false;
  return import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;
}

if (isDirectExecution()) {
  try {
    const { target, linkage } = parseArchiveArgs(process.argv.slice(2));
    const result = verifyNativeArchive({
      target,
      linkage,
      archiveDir: process.env.SHERPA_ONNX_ARCHIVE_DIR,
      manifest: loadNativeArchiveManifest(),
    });
    process.stdout.write(
      "Sherpa-ONNX 2.0.4 " + linkage + " archive bytes match the published digest for " +
        result.target + ": " + result.sizeBytes + " bytes, SHA-256 " + result.sha256 +
        ". This verifies archive-byte integrity only; licensing and runtime admission remain separate.\n",
    );
  } catch (error) {
    process.stderr.write("Sherpa-ONNX 2.0.4 archive verification failed: " + error.message + "\n");
    process.exitCode = 1;
  }
}
