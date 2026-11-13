import { createHash } from "node:crypto";
import { createReadStream, lstatSync, readFileSync, realpathSync } from "node:fs";
import { isAbsolute, join, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { validateDocumentAgainstSchema } from "./validate-language-coverage.mjs";

function isRecord(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function canonicalLanguageTag(value) {
  if (typeof value !== "string") return null;
  try {
    return Intl.getCanonicalLocales(value)[0]?.toLowerCase() ?? null;
  } catch {
    return null;
  }
}

export function isSafeArtifactPath(value) {
  if (typeof value !== "string" || value.length === 0 || value.includes("\0")) return false;
  if (value.startsWith("/") || value.indexOf(String.fromCharCode(92)) >= 0 || isAbsolute(value)) return false;
  if (/^[a-zA-Z]:/.test(value) || value.includes(":")) return false;
  const segments = value.split("/");
  return segments.every((segment) => segment.length > 0 && segment !== "." && segment !== "..");
}

function validateHttpsUrls(urls, path, errors) {
  if (!Array.isArray(urls)) return;
  urls.forEach((value, index) => {
    try {
      const parsed = new URL(value);
      if (parsed.protocol !== "https:") errors.push(path + "[" + index + "]: evidence URLs must use HTTPS");
    } catch {
      errors.push(path + "[" + index + "]: invalid evidence URL");
    }
  });
}

export function validateModelPackManifest(manifest, schema, languageCatalogue) {
  const errors = validateDocumentAgainstSchema(manifest, schema);
  if (!isRecord(manifest)) return errors;

  const knownTags = new Set(
    (Array.isArray(languageCatalogue?.languages) ? languageCatalogue.languages : [])
      .map((entry) => canonicalLanguageTag(entry?.tag))
      .filter(Boolean)
  );
  const artifacts = Array.isArray(manifest.artifacts) ? manifest.artifacts : [];
  const paths = new Set();
  let calculatedSize = 0;

  for (const artifact of artifacts) {
    if (!isRecord(artifact)) continue;
    const path = artifact.path;
    if (!isSafeArtifactPath(path)) {
      errors.push("artifact path " + String(path) + ": must be a safe relative POSIX path without dot segments or platform-specific separators");
    } else {
      const key = path.toLowerCase();
      if (paths.has(key)) errors.push("duplicate artifact path: " + path);
      paths.add(key);
    }
    if (Number.isSafeInteger(artifact.size_bytes) && artifact.size_bytes > 0) {
      calculatedSize += artifact.size_bytes;
      if (!Number.isSafeInteger(calculatedSize)) {
        errors.push("artifact sizes: total exceeds JavaScript's safe integer range");
        calculatedSize = Number.NaN;
      }
    }
  }

  if (Number.isSafeInteger(manifest.total_size_bytes) && Number.isSafeInteger(calculatedSize) && manifest.total_size_bytes !== calculatedSize) {
    errors.push("total_size_bytes: expected " + calculatedSize + " from the artifact inventory");
  }

  const languages = Array.isArray(manifest.language_claims) ? manifest.language_claims : [];
  const seenLanguageTags = new Set();
  for (const claim of languages) {
    if (!isRecord(claim)) continue;
    const canonical = canonicalLanguageTag(claim.tag);
    if (!canonical) {
      errors.push("language claim " + String(claim.tag) + ": invalid BCP 47 tag");
    } else {
      if (seenLanguageTags.has(canonical)) errors.push("duplicate language claim: " + claim.tag);
      seenLanguageTags.add(canonical);
      if (knownTags.size > 0 && !knownTags.has(canonical)) {
        errors.push("language claim " + claim.tag + ": tag is absent from the Brightdesk language catalogue");
      }
    }
    if (claim.claim_status === "verified") {
      errors.push("language claim " + claim.tag + ": model-pack metadata cannot mark recognition support verified");
    }
    validateHttpsUrls(claim.evidence_urls, "language claim " + claim.tag + " evidence_urls", errors);
  }

  if (isRecord(manifest.licensing)) {
    validateHttpsUrls(manifest.licensing.evidence_urls, "licensing.evidence_urls", errors);
    if (manifest.licensing.review_status === "restricted" && manifest.status === "approved-for-local-delivery") {
      errors.push("licensing: restricted material cannot be approved for local delivery");
    }
  }
  if (isRecord(manifest.provenance)) {
    validateHttpsUrls(manifest.provenance.source_urls, "provenance.source_urls", errors);
  }

  if (manifest.status === "approved-for-local-delivery") {
    if (artifacts.length === 0) errors.push("approved pack: at least one artifact is required");
    if (!isRecord(manifest.licensing) || manifest.licensing.review_status !== "independently-reviewed" || typeof manifest.licensing.spdx_id !== "string") {
      errors.push("approved pack: an independently reviewed SPDX licence is required");
    }
    if (!isRecord(manifest.audio_contract) || !manifest.audio_contract.sample_format || !manifest.audio_contract.sample_rate_hz || !manifest.audio_contract.channels) {
      errors.push("approved pack: sample format, sample rate, and channel count must be explicit");
    }
    if (!isRecord(manifest.provenance) || !Array.isArray(manifest.provenance.source_urls) || manifest.provenance.source_urls.length === 0) {
      errors.push("approved pack: at least one provenance source URL is required");
    }
  }
  return errors;
}

function hashFile(path) {
  return new Promise((resolveHash, reject) => {
    const hash = createHash("sha256");
    const stream = createReadStream(path);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("error", reject);
    stream.on("end", () => resolveHash(hash.digest("hex")));
  });
}

export async function verifyArtifactFiles(manifest, rootDirectory) {
  const errors = [];
  if (!isRecord(manifest) || !Array.isArray(manifest.artifacts)) return ["artifact inventory is missing or invalid"];

  let root;
  try {
    root = realpathSync(resolve(rootDirectory));
    if (!lstatSync(root).isDirectory()) return ["artifact root must be a directory"];
  } catch (error) {
    return ["cannot open artifact root: " + error.message];
  }

  for (const artifact of manifest.artifacts) {
    if (!isRecord(artifact) || !isSafeArtifactPath(artifact.path)) continue;
    const segments = artifact.path.split("/");
    let current = root;
    let stat;
    try {
      for (let index = 0; index < segments.length; index += 1) {
        current = join(current, segments[index]);
        stat = lstatSync(current);
        if (stat.isSymbolicLink()) throw new Error("symbolic links are not permitted");
        if (index < segments.length - 1 && !stat.isDirectory()) throw new Error("parent path component is not a directory");
      }
      if (!stat.isFile()) throw new Error("artifact is not a regular file");
      const realFile = realpathSync(current);
      if (realFile !== root && !realFile.startsWith(root + sep)) throw new Error("artifact resolves outside the pack directory");
      if (stat.size !== artifact.size_bytes) throw new Error("size mismatch (expected " + artifact.size_bytes + ", found " + stat.size + ")");
      const digest = await hashFile(current);
      if (digest !== artifact.sha256) throw new Error("SHA-256 mismatch");
    } catch (error) {
      errors.push(artifact.path + ": " + error.message);
    }
  }
  return errors;
}

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

export function validateFiles(manifestPath, schemaPath, languageCataloguePath) {
  const manifest = readJson(manifestPath);
  const schema = readJson(schemaPath);
  const languageCatalogue = readJson(languageCataloguePath);
  return { manifest, errors: validateModelPackManifest(manifest, schema, languageCatalogue) };
}

async function main() {
  const root = process.cwd();
  const args = process.argv.slice(2);
  const filesRootIndex = args.indexOf("--files-root");
  const filesRoot = filesRootIndex >= 0 ? args[filesRootIndex + 1] : null;
  const filesRootValueIndex = filesRootIndex >= 0 ? filesRootIndex + 1 : -1;
  const manifestArg = args.find((arg, index) => index !== filesRootValueIndex && !arg.startsWith("--"));
  if (filesRootIndex >= 0 && (!filesRoot || filesRoot.startsWith("--"))) {
    console.error("--files-root requires a directory path");
    process.exitCode = 1;
    return;
  }

  try {
    const result = validateFiles(
      manifestArg ? resolve(root, manifestArg) : resolve(root, "data/model-pack.example.json"),
      resolve(root, "schemas/model-pack-manifest.schema.json"),
      resolve(root, "data/language-coverage.json")
    );
    if (result.errors.length > 0) {
      console.error("Model-pack manifest validation failed:");
      for (const error of result.errors) console.error("- " + error);
      process.exitCode = 1;
      return;
    }

    if (filesRoot) {
      const fileErrors = await verifyArtifactFiles(result.manifest, filesRoot);
      if (fileErrors.length > 0) {
        console.error("Model-pack artifact verification failed:");
        for (const error of fileErrors) console.error("- " + error);
        process.exitCode = 1;
        return;
      }
    }
    console.log("Validated model pack " + result.manifest.pack_id + " (" + result.manifest.status + "); " + result.manifest.artifacts.length + " declared artifact(s), " + result.manifest.total_size_bytes + " bytes.");
  } catch (error) {
    console.error("Unable to read or validate model-pack data: " + error.message);
    process.exitCode = 1;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await main();
}
