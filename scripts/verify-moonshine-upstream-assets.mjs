#!/usr/bin/env node
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { pathToFileURL } from "node:url";

const MANIFEST_PATH = new URL("../data/moonshine-voice-v0.1.6-assets.json", import.meta.url);
const CRC32C_POLYNOMIAL_REVERSED = 0x82f63b78;

function createCrc32cTable() {
  const table = new Uint32Array(256);
  for (let i = 0; i < table.length; i += 1) {
    let value = i;
    for (let bit = 0; bit < 8; bit += 1) {
      value = (value & 1) ? (value >>> 1) ^ CRC32C_POLYNOMIAL_REVERSED : value >>> 1;
    }
    table[i] = value >>> 0;
  }
  return table;
}

const CRC32C_TABLE = createCrc32cTable();

export function crc32c(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc = CRC32C_TABLE[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

export function crc32cBase64Encodings(value) {
  const bigEndian = Buffer.alloc(4);
  const littleEndian = Buffer.alloc(4);
  bigEndian.writeUInt32BE(value >>> 0, 0);
  littleEndian.writeUInt32LE(value >>> 0, 0);
  return {
    bigEndian: bigEndian.toString("base64"),
    littleEndian: littleEndian.toString("base64"),
  };
}

export function sha256(buffer) {
  return createHash("sha256").update(buffer).digest("hex");
}

export function validateArchiveMemberPaths(members) {
  for (const member of members) {
    const name = member.replaceAll("\\", "/");
    if (name.startsWith("/") || /^[A-Za-z]:\//.test(name)) {
      throw new Error("Archive contains an absolute path: " + member);
    }
    if (name.split("/").some((part) => part === "..")) {
      throw new Error("Archive contains a parent-directory traversal: " + member);
    }
  }
}

async function downloadBuffer(url, label) {
  let lastError;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const response = await fetch(url, {
        redirect: "follow",
        headers: { "user-agent": "Brightdesk-Voice-Upstream-Asset-Verification/1.0" },
        signal: AbortSignal.timeout(300_000),
      });
      if (!response.ok) {
        throw new Error(label + ": HTTP " + response.status);
      }
      return Buffer.from(await response.arrayBuffer());
    } catch (error) {
      lastError = error;
      if (attempt < 3) {
        await new Promise((resolve) => setTimeout(resolve, attempt * 1500));
      }
    }
  }
  throw new Error(label + ": download failed after three attempts: " + (lastError?.message ?? "unknown error"));
}

function listTarMembers(archivePath, label) {
  const result = spawnSync("tar", ["-tzf", archivePath], {
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  });
  if (result.error) {
    throw new Error(label + ": could not run tar: " + result.error.message);
  }
  if (result.status !== 0) {
    throw new Error(label + ": tar listing failed: " + result.stderr);
  }
  const members = result.stdout.split(/\r?\n/).filter(Boolean);
  validateArchiveMemberPaths(members);
  return members;
}

function assertContainsMember(members, suffix, label) {
  const normalised = suffix.replaceAll("\\", "/");
  if (!members.some((name) => name.replaceAll("\\", "/").endsWith(normalised))) {
    throw new Error(label + ": archive does not contain " + suffix);
  }
}

async function verifyRuntimeArchive(runtime, workingDirectory) {
  const label = "runtime " + runtime.platform;
  const archive = await downloadBuffer(runtime.url, label);
  if (archive.length !== runtime.sizeBytes) {
    throw new Error(label + ": size mismatch; expected " + runtime.sizeBytes + ", received " + archive.length);
  }
  const digest = sha256(archive);
  if (digest !== runtime.sha256) {
    throw new Error(label + ": SHA-256 mismatch; expected " + runtime.sha256 + ", received " + digest);
  }

  const archivePath = join(workingDirectory, runtime.platform + ".tar.gz");
  await writeFile(archivePath, archive, { flag: "wx" });
  const members = listTarMembers(archivePath, label);
  assertContainsMember(members, "include/moonshine-c-api.h", label);
  for (const expected of runtime.expectedLibraryFiles) {
    assertContainsMember(members, expected, label);
  }
  const licenceMembers = members.filter((member) =>
    /(^|\/)(license|licence|notice|copying|copyright)([^/]*|\/)/i.test(member)
    || /(^|\/)(third[-_]?party|licenses|licences)(\/|$)/i.test(member)
  );

  return {
    platform: runtime.platform,
    source: runtime.url,
    sizeBytes: archive.length,
    sha256: digest,
    libraryFiles: runtime.expectedLibraryFiles,
    staticLibrary: runtime.static,
    archiveMemberCount: members.length,
    licenceNoticeMembers: licenceMembers,
    inspectedArchiveMembers: members,
  };
}

async function verifyModelFile(file, baseUrl, workingDirectory) {
  const url = baseUrl + "/" + encodeURIComponent(file.name);
  const buffer = await downloadBuffer(url, "model " + file.name);
  if (buffer.length !== file.sizeBytes) {
    throw new Error("model " + file.name + ": size mismatch; expected " + file.sizeBytes + ", received " + buffer.length);
  }
  const digest = sha256(buffer);
  if (digest !== file.sha256) {
    throw new Error("model " + file.name + ": SHA-256 mismatch; expected " + file.sha256 + ", received " + digest);
  }
  const checksum = crc32cBase64Encodings(crc32c(buffer));
  if (
    checksum.bigEndian !== file.upstreamCrc32cBase64
    && checksum.littleEndian !== file.upstreamCrc32cBase64
  ) {
    throw new Error(
      "model " + file.name + ": upstream CRC32C mismatch; expected " + file.upstreamCrc32cBase64
      + ", received " + checksum.bigEndian + " (BE) / " + checksum.littleEndian + " (LE)",
    );
  }

  const tempPath = join(workingDirectory, file.name);
  await writeFile(tempPath, buffer, { flag: "wx" });
  return {
    name: file.name,
    source: url,
    sizeBytes: buffer.length,
    upstreamCrc32cBase64: file.upstreamCrc32cBase64,
    observedCrc32cBase64: checksum.bigEndian === file.upstreamCrc32cBase64
      ? checksum.bigEndian
      : checksum.littleEndian,
    sha256: digest,
  };
}

export async function verifyMoonshineUpstreamAssets({ manifest, outputPath }) {
  if (manifest.schemaVersion !== 1 || manifest.upstream?.release !== "v0.1.6") {
    throw new Error("Unsupported Moonshine upstream asset manifest");
  }
  const workingDirectory = await mkdtemp(join(tmpdir(), "brightdesk-moonshine-assets-"));
  try {
    const runtimeArchives = [];
    for (const runtime of manifest.runtimeArchives) {
      runtimeArchives.push(await verifyRuntimeArchive(runtime, workingDirectory));
    }
    const modelFiles = [];
    for (const file of manifest.model.files) {
      modelFiles.push(await verifyModelFile(file, manifest.model.baseUrl, workingDirectory));
    }

    const evidence = {
      schemaVersion: 1,
      generatedAt: new Date().toISOString(),
      upstream: manifest.upstream,
      model: {
        name: manifest.model.name,
        architecture: manifest.model.architecture,
        language: manifest.model.language,
        quantizationDirectory: manifest.model.quantizationDirectory,
        license: manifest.model.license,
        files: modelFiles,
        totalBytes: modelFiles.reduce((total, file) => total + file.sizeBytes, 0),
      },
      runtimeArchives,
      note: "Hashes are measured from these downloaded bytes; verify this evidence before turning values into a committed production asset lock.",
    };
    await writeFile(outputPath, JSON.stringify(evidence, null, 2) + "\n", { flag: "wx" });
    return evidence;
  } finally {
    await rm(workingDirectory, { recursive: true, force: true });
  }
}

async function main() {
  const outputIndex = process.argv.indexOf("--output");
  if (outputIndex < 0 || !process.argv[outputIndex + 1]) {
    throw new Error("Usage: node scripts/verify-moonshine-upstream-assets.mjs --output <evidence.json>");
  }
  const manifest = JSON.parse(await readFile(MANIFEST_PATH, "utf8"));
  const evidence = await verifyMoonshineUpstreamAssets({
    manifest,
    outputPath: process.argv[outputIndex + 1],
  });
  console.log(JSON.stringify({
    modelName: evidence.model.name,
    modelFileCount: evidence.model.files.length,
    modelBytes: evidence.model.totalBytes,
    runtimePlatforms: evidence.runtimeArchives.map((item) => item.platform),
    output: process.argv[outputIndex + 1],
  }, null, 2));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  main().catch((error) => {
    console.error(error.stack ?? error.message ?? String(error));
    process.exitCode = 1;
  });
}
