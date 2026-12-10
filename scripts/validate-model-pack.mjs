import { createHash, createPublicKey, verify as verifySignature } from "node:crypto";
import { closeSync, constants, createReadStream, fstatSync, lstatSync, openSync, readFileSync, readSync, realpathSync, statSync } from "node:fs";
import { isAbsolute, join, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { validateDocumentAgainstSchema } from "./validate-language-coverage.mjs";
import { unicodeDefaultCaseFold } from "./unicode-case-fold.mjs";

const MAX_METADATA_BYTES = 1024 * 1024;
const WINDOWS_INVALID_FILENAME_CHARACTERS = /[<>"|?*\u0000-\u001f]/;
const WINDOWS_RESERVED_DEVICE_BASENAME = /^(?:con|conin\$|conout\$|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])$/i;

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
  return segments.every((segment) => {
    // Windows trims ASCII spaces at the end of the basename before interpreting a device name.
    // Reject aliases such as `CON .txt` consistently on every platform.
    const deviceBasename = segment.split(".", 1)[0].replace(/ +$/g, "");
    return segment.length > 0 &&
      segment !== "." &&
      segment !== ".." &&
      !segment.startsWith(" ") &&
      !segment.endsWith(" ") &&
      !segment.endsWith(".") &&
      !WINDOWS_INVALID_FILENAME_CHARACTERS.test(segment) &&
      !WINDOWS_RESERVED_DEVICE_BASENAME.test(deviceBasename);
  });
}

function canonicalArtifactPathKey(value) {
  // Use the repository's pinned Unicode default full-fold table rather than
  // runtime lowercase rules. Keep the original path for actual file access.
  return unicodeDefaultCaseFold(value);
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
      const key = canonicalArtifactPathKey(path);
      if (paths.has(key)) errors.push("duplicate artifact path: " + path);
      paths.add(key);
    }
    if (!Number.isSafeInteger(artifact.size_bytes) || artifact.size_bytes <= 0) {
      errors.push("artifact " + String(path) + ": size_bytes must be a positive safe integer");
    } else {
      calculatedSize += artifact.size_bytes;
      if (!Number.isSafeInteger(calculatedSize)) {
        errors.push("artifact sizes: total exceeds JavaScript's safe integer range");
        calculatedSize = Number.NaN;
      }
    }
  }

  if (!Number.isSafeInteger(manifest.total_size_bytes) || manifest.total_size_bytes < 0) {
    errors.push("total_size_bytes must be a non-negative safe integer");
  } else if (Number.isSafeInteger(calculatedSize) && manifest.total_size_bytes !== calculatedSize) {
    errors.push("total_size_bytes: expected " + calculatedSize + " from the artifact inventory");
  }

  if (isRecord(manifest.authenticity) && manifest.authenticity.signature_path !== null) {
    const signaturePath = manifest.authenticity.signature_path;
    if (!isSafeArtifactPath(signaturePath)) {
      errors.push("manifest signature path: must be a safe relative POSIX path");
    } else if (paths.has(canonicalArtifactPathKey(signaturePath))) {
      errors.push("manifest signature path must not overlap an artifact path");
    }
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
    if (!isRecord(manifest.authenticity) || manifest.authenticity.signature_algorithm !== "ed25519" ||
        !isSafeArtifactPath(manifest.authenticity.signature_path) ||
        typeof manifest.authenticity.signing_key_id !== "string") {
      errors.push("approved pack: a detached Ed25519 signature and trusted signing key ID are required");
    }
  }
  return errors;
}

function resolvePackRoot(rootDirectory) {
  const lexicalRoot = resolve(rootDirectory);
  const lexicalStat = lstatSync(lexicalRoot);
  if (lexicalStat.isSymbolicLink()) {
    throw new Error("pack root must not be a symbolic link");
  }
  if (!lexicalStat.isDirectory()) {
    throw new Error("pack root must be a directory");
  }

  const canonicalRoot = realpathSync(lexicalRoot);
  if (!lstatSync(canonicalRoot).isDirectory()) {
    throw new Error("pack root must resolve to a directory");
  }
  return { lexicalRoot, canonicalRoot };
}

function openRegularFileNoFollow(path) {
  const flags = constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0);
  const fd = openSync(path, flags);
  try {
    const stat = fstatSync(fd);
    if (!stat.isFile()) throw new Error("path is not a regular file");
    return { fd, stat };
  } catch (error) {
    closeSync(fd);
    throw error;
  }
}

function assertOpenedPathMatches(path, openedStat, { withinRoot = null, outsideRoot = null } = {}) {
  const canonicalPath = realpathSync(path);
  if (withinRoot && canonicalPath !== withinRoot && !canonicalPath.startsWith(withinRoot + sep)) {
    throw new Error("path resolves outside the permitted directory");
  }
  if (outsideRoot) {
    const relativePath = relative(outsideRoot, canonicalPath);
    if (relativePath === "" || (!relativePath.startsWith(".." + sep) && relativePath !== ".." && !isAbsolute(relativePath))) {
      throw new Error("path resolves inside the prohibited directory");
    }
  }

  const canonicalStat = statSync(canonicalPath);
  if (!canonicalStat.isFile() ||
      canonicalStat.dev !== openedStat.dev ||
      canonicalStat.ino !== openedStat.ino) {
    throw new Error("file path changed while it was being opened");
  }
  return canonicalPath;
}

function readRegularFileNoFollow(path, maximumBytes, pathPolicy = {}) {
  const linkStat = lstatSync(path);
  if (linkStat.isSymbolicLink()) {
    throw new Error("symbolic links are not permitted");
  }
  if (!linkStat.isFile()) {
    throw new Error("path is not a regular file");
  }
  const opened = openRegularFileNoFollow(path);
  try {
    assertOpenedPathMatches(path, opened.stat, pathPolicy);
    if (opened.stat.size > maximumBytes) {
      throw new Error("file exceeds the " + maximumBytes + " byte verification limit");
    }

    // Bound the actual read as well as the initial stat check. This prevents a
    // file that grows after open from bypassing the in-memory verification cap.
    const contents = Buffer.allocUnsafe(maximumBytes + 1);
    let bytesRead = 0;
    while (bytesRead < contents.length) {
      const count = readSync(
        opened.fd,
        contents,
        bytesRead,
        contents.length - bytesRead,
        bytesRead
      );
      if (count === 0) break;
      bytesRead += count;
    }
    if (bytesRead > maximumBytes) {
      throw new Error("file exceeds the " + maximumBytes + " byte verification limit");
    }

    const finalStat = fstatSync(opened.fd);
    if (finalStat.size !== opened.stat.size ||
        finalStat.mtimeMs !== opened.stat.mtimeMs ||
        finalStat.ctimeMs !== opened.stat.ctimeMs) {
      throw new Error("file changed during verification");
    }
    return contents.subarray(0, bytesRead);
  } finally {
    closeSync(opened.fd);
  }
}

function hashFileDescriptor(fd, path, pathPolicy = {}) {
  return new Promise((resolveHash, reject) => {
    const hash = createHash("sha256");
    let stream;
    let settled = false;
    let initialStat;
    let bytesRead = 0n;

    const finish = (error, digest) => {
      if (settled) return;
      settled = true;
      try {
        if (error) throw error;
        const finalStat = fstatSync(fd, { bigint: true });
        if (!finalStat.isFile() ||
            finalStat.dev !== initialStat.dev ||
            finalStat.ino !== initialStat.ino ||
            finalStat.size !== initialStat.size ||
            bytesRead !== initialStat.size ||
            finalStat.mtimeNs !== initialStat.mtimeNs ||
            finalStat.ctimeNs !== initialStat.ctimeNs) {
          throw new Error("file changed during hashing");
        }

        // The descriptor may still reference the original inode after the
        // pathname has been renamed or replaced during hashing. Re-resolve
        // the path after the read and require it to identify this same file.
        assertOpenedPathMatches(path, fstatSync(fd), pathPolicy);
        resolveHash(digest);
      } catch (verificationError) {
        reject(verificationError);
      } finally {
        closeSync(fd);
      }
    };

    try {
      // Nanosecond timestamps avoid losing precision when detecting rapid
      // in-place updates during a large model-file hash.
      initialStat = fstatSync(fd, { bigint: true });
      stream = createReadStream(null, { fd, autoClose: false });
    } catch (error) {
      try {
        closeSync(fd);
      } catch {
        // Preserve the original open/stat error.
      }
      reject(error);
      return;
    }

    stream.on("data", (chunk) => {
      bytesRead += BigInt(chunk.length);
      hash.update(chunk);
    });
    stream.on("error", (error) => finish(error));
    stream.on("end", () => finish(null, hash.digest("hex")));
  });
}

function resolveSafePackFile(root, relativePath) {
  if (!isSafeArtifactPath(relativePath)) throw new Error("unsafe relative path");
  const segments = relativePath.split("/");
  let current = root;
  let stat;
  for (let index = 0; index < segments.length; index += 1) {
    current = join(current, segments[index]);
    stat = lstatSync(current);
    if (stat.isSymbolicLink()) throw new Error("symbolic links are not permitted");
    if (index < segments.length - 1 && !stat.isDirectory()) {
      throw new Error("parent path component is not a directory");
    }
  }
  if (!stat.isFile()) throw new Error("path is not a regular file");
  const realFile = realpathSync(current);
  if (realFile !== root && !realFile.startsWith(root + sep)) {
    throw new Error("path resolves outside the pack directory");
  }
  return { path: current, stat };
}

function parseStrictEd25519PublicKeyPem(value) {
  if (typeof value !== "string") throw new Error("public key PEM must be a string");

  // Accept one canonical SubjectPublicKeyInfo PEM block only. Node's default
  // PEM parser can otherwise accept concatenated blocks and silently use the
  // first key, which makes a trusted keyring entry ambiguous to other tools.
  const normalized = value.trim().replace(/\r\n/g, "\n");
  const lines = normalized.split("\n");
  if (lines.length < 3 ||
      lines[0] !== "-----BEGIN PUBLIC KEY-----" ||
      lines[lines.length - 1] !== "-----END PUBLIC KEY-----") {
    throw new Error("expected exactly one PUBLIC KEY PEM block");
  }

  const encodedLines = lines.slice(1, -1);
  if (encodedLines.length === 0 ||
      encodedLines.some((line) => line.length === 0 ||
        line.length > 64 ||
        !/^[A-Za-z0-9+/]+={0,2}$/.test(line))) {
    throw new Error("public key PEM contains invalid or extra content");
  }

  const encoded = encodedLines.join("");
  const der = Buffer.from(encoded, "base64");
  if (der.length === 0 || der.toString("base64") !== encoded) {
    throw new Error("public key PEM contains invalid base64 data");
  }

  const publicKey = createPublicKey({ key: der, format: "der", type: "spki" });
  if (publicKey.asymmetricKeyType !== "ed25519") {
    throw new Error("public key is not Ed25519");
  }
  return publicKey;
}

export function verifyManifestSignature(manifest, manifestPath, rootDirectory, keyringPath) {
  try {
    const authenticity = manifest?.authenticity;
    if (!isRecord(authenticity) ||
        authenticity.signature_algorithm !== "ed25519" ||
        !isSafeArtifactPath(authenticity.signature_path) ||
        typeof authenticity.signing_key_id !== "string") {
      return ["manifest signature: detached Ed25519 signature metadata is missing or invalid"];
    }

    const { lexicalRoot: lexicalPackRoot, canonicalRoot: packRoot } = resolvePackRoot(rootDirectory);

    const signatureFile = resolveSafePackFile(packRoot, authenticity.signature_path);
    if (signatureFile.stat.size !== 64) {
      return ["manifest signature: Ed25519 signature file must contain exactly 64 bytes"];
    }

    const lexicalManifestPath = resolve(manifestPath);
    const relativeManifestPath = relative(lexicalPackRoot, lexicalManifestPath);
    if (!relativeManifestPath || relativeManifestPath === "." ||
        relativeManifestPath.startsWith(".." + sep) ||
        relativeManifestPath === ".." ||
        isAbsolute(relativeManifestPath)) {
      return ["manifest signature: manifest file must be inside the pack directory"];
    }
    const manifestFile = resolveSafePackFile(packRoot, relativeManifestPath.split(sep).join("/"));
    if (manifestFile.stat.size > MAX_METADATA_BYTES) {
      return ["manifest signature: manifest exceeds the 1 MiB verification limit"];
    }
    const manifestBytes = readRegularFileNoFollow(manifestFile.path, MAX_METADATA_BYTES, { withinRoot: packRoot });
    const signedManifest = JSON.parse(manifestBytes.toString("utf8"));
    if (JSON.stringify(signedManifest) !== JSON.stringify(manifest)) {
      return ["manifest signature: file contents differ from the metadata that was validated"];
    }

    const lexicalKeyringPath = resolve(keyringPath);
    const canonicalKeyringPath = realpathSync(lexicalKeyringPath);
    const isWithin = (directory, candidate) => {
      const rel = relative(directory, candidate);
      return rel === "" || (!rel.startsWith(".." + sep) && rel !== ".." && !isAbsolute(rel));
    };
    if (isWithin(lexicalPackRoot, lexicalKeyringPath) || isWithin(packRoot, canonicalKeyringPath)) {
      return ["manifest signature: trusted keyring must be provisioned outside the model-pack directory"];
    }

    const keyringBytes = readRegularFileNoFollow(lexicalKeyringPath, MAX_METADATA_BYTES, { outsideRoot: packRoot });
    const keyring = JSON.parse(keyringBytes.toString("utf8"));
    const keyringSchema = JSON.parse(readFileSync(
      new URL("../schemas/model-pack-trusted-keyring.schema.json", import.meta.url),
      "utf8"
    ));
    const keyringErrors = validateDocumentAgainstSchema(keyring, keyringSchema);
    if (keyringErrors.length > 0) {
      return ["trusted keyring: " + keyringErrors[0]];
    }

    const seenKeyIds = new Set();
    const parsedPublicKeys = new Map();
    for (const entry of keyring.keys) {
      if (seenKeyIds.has(entry.key_id)) {
        return ["trusted keyring: duplicate key ID: " + entry.key_id];
      }
      seenKeyIds.add(entry.key_id);

      const entryPem = entry.public_key_pem.trim();
      if (!entryPem.startsWith("-----BEGIN PUBLIC KEY-----") ||
          !entryPem.endsWith("-----END PUBLIC KEY-----") ||
          /-----BEGIN [A-Z ]*PRIVATE KEY-----/.test(entryPem)) {
        return ["trusted keyring: public keys only; invalid PEM for key ID " + entry.key_id];
      }

      try {
        parsedPublicKeys.set(entry.key_id, parseStrictEd25519PublicKeyPem(entryPem));
      } catch {
        return ["trusted keyring: invalid PEM public key for key ID " + entry.key_id];
      }
    }

    const matchingKeys = keyring.keys.filter((key) => key.key_id === authenticity.signing_key_id);
    if (matchingKeys.length !== 1) {
      return ["manifest signature: signing key ID must resolve to exactly one trusted key"];
    }
    const key = matchingKeys[0];
    if (key.status !== "active" || key.purpose !== "model-pack-signing" || key.algorithm !== "ed25519") {
      return ["manifest signature: signing key is revoked or not authorised for model-pack signing"];
    }

    const publicKey = parsedPublicKeys.get(key.key_id);
    if (!publicKey) {
      return ["manifest signature: trusted signing public key was not parsed"];
    }
    const signature = readRegularFileNoFollow(signatureFile.path, 64, { withinRoot: packRoot });
    if (signature.length !== 64) {
      return ["manifest signature: Ed25519 signature file must contain exactly 64 bytes"];
    }
    if (!verifySignature(null, manifestBytes, publicKey, signature)) {
      return ["manifest signature: Ed25519 verification failed"];
    }
    return [];
  } catch (error) {
    return ["manifest signature: " + error.message];
  }
}

export async function verifyArtifactFiles(manifest, rootDirectory) {
  const errors = [];
  if (!isRecord(manifest) || !Array.isArray(manifest.artifacts)) return ["artifact inventory is missing or invalid"];

  let root;
  try {
    root = resolvePackRoot(rootDirectory).canonicalRoot;
  } catch (error) {
    return ["cannot open artifact root: " + error.message];
  }

  const seenArtifactPaths = new Set();
  for (const [index, artifact] of manifest.artifacts.entries()) {
    if (!isRecord(artifact)) {
      errors.push("artifact entry " + (index + 1) + ": invalid artifact record");
      continue;
    }
    if (!isSafeArtifactPath(artifact.path)) {
      errors.push("artifact entry " + (index + 1) + ": unsafe relative artifact path");
      continue;
    }

    const pathKey = canonicalArtifactPathKey(artifact.path);
    if (seenArtifactPaths.has(pathKey)) {
      errors.push("duplicate artifact path: " + artifact.path);
      continue;
    }
    seenArtifactPaths.add(pathKey);

    let hasInvalidMetadata = false;
    if (!Number.isSafeInteger(artifact.size_bytes) || artifact.size_bytes <= 0) {
      errors.push(artifact.path + ": size_bytes must be a positive safe integer");
      hasInvalidMetadata = true;
    }
    if (typeof artifact.sha256 !== "string" || !/^[a-f0-9]{64}$/.test(artifact.sha256)) {
      errors.push(artifact.path + ": sha256 must be a lowercase 64-character hexadecimal digest");
      hasInvalidMetadata = true;
    }
    if (hasInvalidMetadata) continue;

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
      const opened = openRegularFileNoFollow(current);
      try {
        assertOpenedPathMatches(current, opened.stat, { withinRoot: root });
        if (opened.stat.size !== artifact.size_bytes) {
          throw new Error("size mismatch (expected " + artifact.size_bytes + ", found " + opened.stat.size + ")");
        }
      } catch (error) {
        closeSync(opened.fd);
        throw error;
      }
      const digest = await hashFileDescriptor(opened.fd, current, { withinRoot: root });
      if (digest !== artifact.sha256) throw new Error("SHA-256 mismatch");
    } catch (error) {
      errors.push(artifact.path + ": " + error.message);
    }
  }
  return errors;
}

function readJson(path, maximumBytes = MAX_METADATA_BYTES) {
  return JSON.parse(readRegularFileNoFollow(path, maximumBytes).toString("utf8"));
}

export function validateFiles(manifestPath, schemaPath, languageCataloguePath) {
  const manifest = readJson(manifestPath);
  const schema = readJson(schemaPath);
  const languageCatalogue = readJson(languageCataloguePath);
  return { manifest, errors: validateModelPackManifest(manifest, schema, languageCatalogue) };
}

export function parseModelPackArguments(args) {
  if (!Array.isArray(args)) {
    throw new Error("arguments must be supplied as an array");
  }

  const parsed = { manifestPath: null, filesRoot: null, keyringPath: null };
  const seenOptions = new Set();

  for (let index = 0; index < args.length; index += 1) {
    const argument = args[index];
    if (typeof argument !== "string" || argument.length === 0) {
      throw new Error("arguments must be non-empty strings");
    }

    if (argument === "--files-root" || argument === "--trusted-keyring") {
      if (seenOptions.has(argument)) {
        throw new Error(argument + " may only be specified once");
      }
      seenOptions.add(argument);

      const value = args[index + 1];
      if (typeof value !== "string" || value.length === 0 || value.startsWith("--")) {
        const description = argument === "--files-root" ? "a directory path" : "a file path";
        throw new Error(argument + " requires " + description);
      }
      if (argument === "--files-root") parsed.filesRoot = value;
      else parsed.keyringPath = value;
      index += 1;
      continue;
    }

    if (argument.startsWith("--")) {
      throw new Error("unknown option: " + argument);
    }
    if (parsed.manifestPath !== null) {
      throw new Error("only one manifest path may be supplied");
    }
    parsed.manifestPath = argument;
  }

  return parsed;
}

async function main() {
  const root = process.cwd();
  let parsedArguments;
  try {
    parsedArguments = parseModelPackArguments(process.argv.slice(2));
  } catch (error) {
    console.error("Invalid model-pack arguments: " + error.message);
    process.exitCode = 1;
    return;
  }
  const { manifestPath: manifestArg, filesRoot, keyringPath } = parsedArguments;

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

    if (keyringPath && !result.manifest.authenticity?.signature_path) {
      console.error("--trusted-keyring requires a manifest with detached signature metadata");
      process.exitCode = 1;
      return;
    }

    if (result.manifest.status === "approved-for-local-delivery" && (!filesRoot || !keyringPath)) {
      console.error("Approved model packs require both --files-root and --trusted-keyring for cryptographic verification");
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
    if (result.manifest.authenticity?.signature_path) {
      if (!filesRoot || !keyringPath) {
        console.error("Signed model packs require both --files-root and --trusted-keyring for verification");
        process.exitCode = 1;
        return;
      }
      const signatureErrors = verifyManifestSignature(
        result.manifest,
        manifestArg ? resolve(root, manifestArg) : resolve(root, "data/model-pack.example.json"),
        filesRoot,
        resolve(root, keyringPath)
      );
      if (signatureErrors.length > 0) {
        console.error("Model-pack authenticity verification failed:");
        for (const error of signatureErrors) console.error("- " + error);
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
