"use strict";

// Stages the offline dictation runtime and model beside the Brightdesk Voice native host.
//
// This runs at build time only. Every download comes from the official Moonshine Voice v0.1.6
// release and model locations pinned in data/moonshine-voice-v0.1.6-assets.json, and is kept
// only if its size and SHA-256 match. The installed product never downloads anything: the
// native host checks the staged model files against the same pins before it loads them.

const crypto = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const PACKAGE_ROOT = path.resolve(__dirname, "..");
const ASSET_MANIFEST = path.join(PACKAGE_ROOT, "data", "moonshine-voice-v0.1.6-assets.json");
// Shipped beside the runtime: Moonshine and its sources, and the ONNX Runtime library it loads
// (version 1.23.2, read from the library in the pinned Linux archive) with its own notices.
const NOTICES = Object.freeze({
  "THIRD-PARTY-NOTICES-MOONSHINE.md": path.join(PACKAGE_ROOT, "THIRD-PARTY-NOTICES-MOONSHINE-v0.1.6.md"),
  "LICENSE-ONNXRUNTIME.txt": path.join(PACKAGE_ROOT, "licenses", "ONNXRUNTIME-1.23.2-LICENSE.txt"),
  "THIRD-PARTY-NOTICES-ONNXRUNTIME.txt": path.join(PACKAGE_ROOT, "licenses", "ONNXRUNTIME-1.23.2-THIRD-PARTY-NOTICES.txt")
});
const PACK_MANIFEST = "dictation-manifest.json";
const MAX_DOWNLOAD_BYTES = 256 * 1024 * 1024;

// The C functions the Brightdesk adapter calls. A library linked here exports these and nothing else.
const EXPORTED_FUNCTIONS = Object.freeze([
  "moonshine_get_version",
  "moonshine_load_transcriber_from_files",
  "moonshine_free_transcriber",
  "moonshine_create_stream",
  "moonshine_free_stream",
  "moonshine_start_stream",
  "moonshine_stop_stream",
  "moonshine_transcribe_add_audio_to_stream",
  "moonshine_transcribe_stream"
]);

// Microsoft's C++ runtime, which the Windows ONNX Runtime and Moonshine libraries were built
// against. Microsoft allows these files to ship beside a program that uses them.
const WINDOWS_CPP_RUNTIME = Object.freeze(["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "msvcp140_1.dll"]);

// How each build gets a loadable Moonshine library from the official v0.1.6 release.
// Linux ships one ready to use. macOS and Windows ship static libraries, linked here into a
// library of their own; the macOS archive's Intel slice holds no Moonshine code, so a macOS build
// links Apple Silicon only, and Intel Macs report dictation as unavailable.
const RUNTIMES = Object.freeze({
  "linux-x64": Object.freeze({
    archivePlatform: "linux-x86_64",
    kind: "copy",
    libraries: Object.freeze({
      "libmoonshine.so": "lib/libmoonshine.so",
      "libonnxruntime.so.1": "lib/libonnxruntime.so.1"
    })
  }),
  "darwin-arm64": Object.freeze({ archivePlatform: "macos-arm64", kind: "link-macos" }),
  // prepareNativeHost builds one universal2 macOS host; its Apple Silicon half uses this library.
  "darwin-universal2": Object.freeze({ archivePlatform: "macos-arm64", kind: "link-macos" }),
  "win32-x64": Object.freeze({ archivePlatform: "windows-x86_64", kind: "link-windows" })
});
const DYNAMIC_RUNTIMES = RUNTIMES;

function runChecked(program, args, options = {}) {
  const result = spawnSync(program, args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, ...options });
  if (result.error) throw new Error(program + " could not run: " + result.error.message);
  if (result.status !== 0) {
    throw new Error(program + " failed (" + result.status + "):\n" + (result.stdout || "") + (result.stderr || ""));
  }
  return result.stdout || "";
}

function linkMacos({ extractedRoot, members, runtimeDirectory, scratch }) {
  const archive = memberFile(extractedRoot, members, "lib/libmoonshine.a");
  const exportsFile = path.join(scratch, "exports.txt");
  fs.writeFileSync(exportsFile, EXPORTED_FUNCTIONS.map(name => "_" + name).join("\n") + "\n");
  const output = path.join(runtimeDirectory, "libmoonshine.dylib");
  runChecked("xcrun", [
    "clang", "-dynamiclib", "-arch", "arm64", "-mmacosx-version-min=12.0",
    "-install_name", "@rpath/libmoonshine.dylib",
    "-Wl,-exported_symbols_list," + exportsFile,
    ...EXPORTED_FUNCTIONS.map(name => "-Wl,-u,_" + name),
    archive,
    "-framework", "CoreML", "-framework", "Foundation", "-framework", "CoreFoundation",
    "-lc++", "-o", output
  ]);
}

function visualStudioRoot() {
  const vswhere = path.join(process.env["ProgramFiles(x86)"] || "C:\\Program Files (x86)",
    "Microsoft Visual Studio", "Installer", "vswhere.exe");
  const root = runChecked(vswhere, ["-latest", "-products", "*", "-requires",
    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"]).trim();
  if (!root) throw new Error("No Visual Studio installation with the x64 C++ tools was found");
  return root;
}

function windowsCppRuntimeFolder(root) {
  const redist = path.join(root, "VC", "Redist", "MSVC");
  for (const version of fs.readdirSync(redist).filter(name => /^\d+\./.test(name)).sort().reverse()) {
    const x64 = path.join(redist, version, "x64");
    if (!fs.existsSync(x64)) continue;
    const crt = fs.readdirSync(x64).find(name => /^Microsoft\.VC\d+\.CRT$/.test(name));
    if (crt && WINDOWS_CPP_RUNTIME.every(file => fs.existsSync(path.join(x64, crt, file)))) {
      return path.join(x64, crt);
    }
  }
  throw new Error("The Visual Studio x64 C++ runtime redistributable was not found under " + redist);
}

// The newest folder in `parent` whose name starts with a version number and holds `probe`.
function newestVersionFolder(parent, probe) {
  const versions = fs.existsSync(parent)
    ? fs.readdirSync(parent).filter(name => /^\d+(\.\d+)+$/.test(name))
    : [];
  versions.sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));
  const found = versions.find(version => fs.existsSync(path.join(parent, version, probe)));
  if (!found) throw new Error("No folder under " + parent + " holds " + probe);
  return path.join(parent, found);
}

// Finds the x64 linker and the MSVC and Windows SDK library folders directly. Visual Studio's
// vcvars script is not used: it fails with "The input line is too long" under a long PATH.
function windowsToolchain(root) {
  const msvc = newestVersionFolder(path.join(root, "VC", "Tools", "MSVC"), path.join("bin", "Hostx64", "x64", "link.exe"));
  const kits = path.join(process.env["ProgramFiles(x86)"] || "C:\\Program Files (x86)", "Windows Kits", "10", "Lib");
  const sdk = newestVersionFolder(kits, path.join("um", "x64", "kernel32.lib"));
  return {
    linker: path.join(msvc, "bin", "Hostx64", "x64", "link.exe"),
    libraryFolders: [path.join(msvc, "lib", "x64"), path.join(sdk, "um", "x64"), path.join(sdk, "ucrt", "x64")]
  };
}

function linkWindows({ extractedRoot, members, runtimeDirectory, scratch }) {
  const lib = name => memberFile(extractedRoot, members, "lib/" + name);
  const definition = path.join(scratch, "moonshine.def");
  fs.writeFileSync(definition, "LIBRARY moonshine\r\nEXPORTS\r\n" +
    EXPORTED_FUNCTIONS.map(name => "  " + name).join("\r\n") + "\r\n");
  const root = visualStudioRoot();
  const { linker, libraryFolders } = windowsToolchain(root);
  const output = path.join(runtimeDirectory, "moonshine.dll");
  runChecked(linker, [
    "/NOLOGO", "/DLL", "/MACHINE:X64", "/OUT:" + output, "/DEF:" + definition,
    "/IMPLIB:" + path.join(scratch, "moonshine-import.lib"),
    ...libraryFolders.map(folder => "/LIBPATH:" + folder),
    ...["moonshine.lib", "moonshine-utils.lib", "bin-tokenizer.lib", "ort-utils.lib", "onnxruntime.lib"].map(lib)
  ], { cwd: scratch });
  // The export file is a build leftover, not part of the runtime.
  fs.rmSync(path.join(runtimeDirectory, "moonshine.exp"), { force: true });
  fs.copyFileSync(lib("onnxruntime.dll"), path.join(runtimeDirectory, "onnxruntime.dll"));
  const crt = windowsCppRuntimeFolder(root);
  for (const file of WINDOWS_CPP_RUNTIME) fs.copyFileSync(path.join(crt, file), path.join(runtimeDirectory, file));
}

const LINKERS = Object.freeze({ "link-macos": linkMacos, "link-windows": linkWindows });

function sha256Of(buffer) {
  return crypto.createHash("sha256").update(buffer).digest("hex");
}

function sha256File(filePath) {
  return sha256Of(fs.readFileSync(filePath));
}

function readAssets(manifestPath = ASSET_MANIFEST) {
  const assets = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  if (assets.schemaVersion !== 1 || !assets.model || !Array.isArray(assets.model.files) ||
      !Array.isArray(assets.runtimeArchives)) {
    throw new Error("The Moonshine asset manifest is not schema version 1");
  }
  for (const file of assets.model.files) {
    if (typeof file.name !== "string" || path.basename(file.name) !== file.name ||
        !Number.isSafeInteger(file.sizeBytes) || file.sizeBytes <= 0 ||
        !/^[a-f0-9]{64}$/.test(file.sha256)) {
      throw new Error("The Moonshine asset manifest has an invalid model file entry");
    }
  }
  return assets;
}

function validateArchiveMemberPaths(members) {
  for (const member of members) {
    const name = member.replaceAll("\\", "/");
    if (name.startsWith("/") || /^[A-Za-z]:\//.test(name) || name.split("/").includes("..")) {
      throw new Error("The runtime archive contains a path outside itself: " + member);
    }
  }
}

async function download(url, { sizeBytes, sha256, fetchImpl, label }) {
  if (!url.startsWith("https://")) throw new Error(label + ": only HTTPS sources are used");
  let lastError;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const response = await fetchImpl(url, {
        redirect: "follow",
        headers: { "user-agent": "Brightdesk-Voice-Dictation-Packaging/1.0" },
        signal: AbortSignal.timeout(300_000)
      });
      if (!response.ok) throw new Error(label + ": HTTP " + response.status);
      const buffer = Buffer.from(await response.arrayBuffer());
      if (buffer.length > MAX_DOWNLOAD_BYTES) throw new Error(label + ": download is too large");
      if (sizeBytes !== undefined && buffer.length !== sizeBytes) {
        throw new Error(label + ": size " + buffer.length + " differs from the pinned " + sizeBytes);
      }
      const digest = sha256Of(buffer);
      if (digest !== sha256) {
        throw new Error(label + ": SHA-256 " + digest + " differs from the pinned " + sha256);
      }
      return buffer;
    } catch (error) {
      lastError = error;
      // A file that arrived but does not match its pin is never retried into acceptance.
      if (/differs from the pinned|too large|only HTTPS/.test(error.message)) throw error;
      if (attempt < 3) await new Promise(resolve => setTimeout(resolve, attempt * 1500));
    }
  }
  throw new Error(label + ": download failed after three attempts: " + (lastError?.message ?? "unknown error"));
}

function writeFileExclusive(filePath, buffer) {
  fs.writeFileSync(filePath, buffer, { flag: "wx", mode: 0o644 });
}

// Windows' own tar, never one found first on PATH: Git's GNU tar reads "D:\\..." as a remote host.
const TAR = process.platform === "win32"
  ? path.join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe")
  : "tar";

function defaultExtractArchive(archivePath, intoDirectory) {
  const listing = spawnSync(TAR, ["-tzf", archivePath], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (listing.status !== 0) throw new Error("The runtime archive could not be listed: " + listing.stderr);
  const members = listing.stdout.split(/\r?\n/).filter(Boolean);
  validateArchiveMemberPaths(members);
  const extracted = spawnSync(TAR, ["-xzf", archivePath, "--no-same-owner", "-C", intoDirectory], { encoding: "utf8" });
  if (extracted.status !== 0) throw new Error("The runtime archive could not be extracted: " + extracted.stderr);
  return members;
}

// Returns the regular file an archive member resolves to, refusing anything outside the archive.
function memberFile(extractedRoot, members, suffix) {
  const matches = members.filter(member => member.replaceAll("\\", "/").endsWith("/" + suffix) ||
    member.replaceAll("\\", "/") === suffix);
  if (matches.length !== 1) throw new Error("The runtime archive has " + matches.length + " copies of " + suffix);
  const root = fs.realpathSync(extractedRoot);
  const resolved = fs.realpathSync(path.join(extractedRoot, matches[0]));
  if (!resolved.startsWith(root + path.sep) || !fs.statSync(resolved).isFile()) {
    throw new Error("The runtime archive's " + suffix + " is not a file inside the archive");
  }
  return resolved;
}

function verifyExistingPack(packDirectory) {
  try {
    const manifest = JSON.parse(fs.readFileSync(path.join(packDirectory, PACK_MANIFEST), "utf8"));
    if (manifest.version !== 1 || !Array.isArray(manifest.files) || manifest.files.length === 0) return null;
    for (const entry of manifest.files) {
      const relative = String(entry.path);
      if (!/^(runtime|model)\/[^/\\]+$/.test(relative)) return null;
      const filePath = path.join(packDirectory, relative);
      const stats = fs.lstatSync(filePath);
      if (!stats.isFile() || stats.isSymbolicLink() || sha256File(filePath) !== entry.sha256) return null;
    }
    return manifest;
  } catch {
    return null;
  }
}

/**
 * Stages `<destinationDirectory>/dictation/{runtime,model}` for one platform build.
 * Resolves to `{ available: false, reason }` where Moonshine publishes no loadable runtime.
 */
async function prepareDictationPack({
  destinationDirectory,
  platform = process.platform,
  arch = process.arch,
  fetchImpl = globalThis.fetch,
  extractArchive = defaultExtractArchive,
  linkers = LINKERS,
  assetManifestPath = ASSET_MANIFEST
} = {}) {
  if (typeof destinationDirectory !== "string" || !path.isAbsolute(destinationDirectory)) {
    throw new TypeError("destinationDirectory must be an absolute path");
  }
  const runtime = RUNTIMES[platform + "-" + arch];
  if (!runtime) {
    return Object.freeze({
      available: false,
      reason: "Moonshine Voice v0.1.6 publishes no loadable runtime library for " + platform + "-" + arch
    });
  }
  const packDirectory = path.join(destinationDirectory, "dictation");
  const existing = verifyExistingPack(packDirectory);
  if (existing) return Object.freeze({ available: true, directory: packDirectory, manifest: existing, reused: true });

  const assets = readAssets(assetManifestPath);
  const archive = assets.runtimeArchives.find(entry => entry.platform === runtime.archivePlatform);
  if (!archive || archive.static !== (runtime.kind !== "copy")) {
    throw new Error("The asset manifest has no matching runtime archive for " + runtime.archivePlatform);
  }

  fs.rmSync(packDirectory, { recursive: true, force: true });
  const runtimeDirectory = path.join(packDirectory, "runtime");
  const modelDirectory = path.join(packDirectory, "model");
  fs.mkdirSync(runtimeDirectory, { recursive: true });
  fs.mkdirSync(modelDirectory, { recursive: true });

  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-dictation-"));
  try {
    const archiveBuffer = await download(archive.url, {
      sizeBytes: archive.sizeBytes,
      sha256: archive.sha256,
      fetchImpl,
      label: "runtime " + runtime.archivePlatform
    });
    const archivePath = path.join(scratch, "runtime.tar.gz");
    writeFileExclusive(archivePath, archiveBuffer);
    const extractedRoot = path.join(scratch, "extracted");
    fs.mkdirSync(extractedRoot);
    const members = extractArchive(archivePath, extractedRoot);
    validateArchiveMemberPaths(members);
    if (runtime.kind === "copy") {
      for (const [name, member] of Object.entries(runtime.libraries)) {
        // A library link in the archive is copied as the file it names.
        fs.copyFileSync(memberFile(extractedRoot, members, member), path.join(runtimeDirectory, name));
      }
    } else {
      linkers[runtime.kind]({ extractedRoot, members, runtimeDirectory, scratch });
    }
  } finally {
    fs.rmSync(scratch, { recursive: true, force: true });
  }

  const base = assets.model.baseUrl;
  for (const file of assets.model.files) {
    const buffer = await download(base + "/" + encodeURIComponent(file.name), {
      sizeBytes: file.sizeBytes,
      sha256: file.sha256,
      fetchImpl,
      label: "model " + file.name
    });
    writeFileExclusive(path.join(modelDirectory, file.name), buffer);
  }

  for (const [name, source] of Object.entries(NOTICES)) {
    fs.copyFileSync(source, path.join(packDirectory, name));
  }
  const files = [];
  for (const folder of ["runtime", "model"]) {
    for (const name of fs.readdirSync(path.join(packDirectory, folder)).sort()) {
      files.push({ path: folder + "/" + name, sha256: sha256File(path.join(packDirectory, folder, name)) });
    }
  }
  const manifest = {
    version: 1,
    release: assets.upstream.release,
    commit: assets.upstream.commit,
    model: assets.model.name,
    platform,
    arch,
    files
  };
  fs.writeFileSync(path.join(packDirectory, PACK_MANIFEST), JSON.stringify(manifest, null, 2) + "\n", { mode: 0o644 });
  return Object.freeze({ available: true, directory: packDirectory, manifest });
}

module.exports = {
  prepareDictationPack,
  NOTICES,
  verifyExistingPack,
  validateArchiveMemberPaths,
  DYNAMIC_RUNTIMES,
  RUNTIMES,
  EXPORTED_FUNCTIONS,
  WINDOWS_CPP_RUNTIME
};

if (require.main === module) {
  const [destinationDirectory, platform, arch] = process.argv.slice(2);
  prepareDictationPack({ destinationDirectory, platform: platform || undefined, arch: arch || undefined })
    .then(result => {
      process.stdout.write(JSON.stringify({ available: result.available, reason: result.reason }) + "\n");
    })
    .catch(error => {
      process.stderr.write("Brightdesk Voice dictation packaging failed: " + error.message + "\n");
      process.exitCode = 1;
    });
}
