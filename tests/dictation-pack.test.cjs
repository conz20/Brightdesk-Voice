"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {
  prepareDictationPack,
  verifyExistingPack,
  validateArchiveMemberPaths,
  EXPORTED_FUNCTIONS
} = require("../scripts/prepare-dictation-pack.cjs");
const { wordMatch } = require("../scripts/check-dictation-speech.cjs");

const sha256 = buffer => crypto.createHash("sha256").update(buffer).digest("hex");

function fixture() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "bd-dictation-pack-test-"));
  const archive = Buffer.from("runtime archive bytes");
  const model = { "encoder.ort": Buffer.from("encoder"), "tokenizer.bin": Buffer.from("tokens") };
  const manifest = {
    schemaVersion: 1,
    upstream: { release: "v0.1.6", commit: "d8d8fa29d05ca67441a7719e70099f9f48917a93" },
    runtimeArchives: [{
      platform: "linux-x86_64",
      url: "https://example.invalid/runtime.tar.gz",
      sizeBytes: archive.length,
      sha256: sha256(archive),
      static: false
    }],
    model: {
      name: "tiny-streaming-en",
      baseUrl: "https://example.invalid/model",
      files: Object.entries(model).map(([name, bytes]) => ({ name, sizeBytes: bytes.length, sha256: sha256(bytes) }))
    }
  };
  const manifestPath = path.join(root, "assets.json");
  fs.writeFileSync(manifestPath, JSON.stringify(manifest));
  const served = new Map([[manifest.runtimeArchives[0].url, archive]]);
  for (const [name, bytes] of Object.entries(model)) served.set(manifest.model.baseUrl + "/" + name, bytes);
  const requests = [];
  const fetchImpl = async url => {
    requests.push(url);
    const body = served.get(url);
    if (!body) return { ok: false, status: 404 };
    return { ok: true, status: 200, arrayBuffer: async () => body };
  };
  const extractArchive = (_archivePath, into) => {
    const lib = path.join(into, "moonshine-voice", "lib");
    fs.mkdirSync(lib, { recursive: true });
    fs.writeFileSync(path.join(lib, "libmoonshine.so"), "moonshine");
    fs.writeFileSync(path.join(lib, "libonnxruntime.so.1.20.1"), "onnxruntime");
    // The archive names the library by its link, as the official one does.
    fs.symlinkSync("libonnxruntime.so.1.20.1", path.join(lib, "libonnxruntime.so.1"));
    return ["moonshine-voice/lib/libmoonshine.so", "moonshine-voice/lib/libonnxruntime.so.1",
      "moonshine-voice/lib/libonnxruntime.so.1.20.1"];
  };
  return { root, manifestPath, served, requests, fetchImpl, extractArchive, model, manifest, archive };
}

// Adds the static macOS and Windows archives to a fixture, served with the same bytes.
function withStaticArchives(f) {
  for (const platform of ["macos-arm64", "windows-x86_64"]) {
    const url = "https://example.invalid/" + platform + ".tar.gz";
    f.manifest.runtimeArchives.push({ platform, url, sizeBytes: f.archive.length, sha256: sha256(f.archive), static: true });
    f.served.set(url, f.archive);
  }
  fs.writeFileSync(f.manifestPath, JSON.stringify(f.manifest));
  return f;
}

test("a build Moonshine v0.1.6 cannot serve reports dictation as unavailable", async () => {
  for (const [platform, arch] of [["darwin", "x64"], ["win32", "arm64"], ["linux", "arm64"]]) {
    const result = await prepareDictationPack({ destinationDirectory: os.tmpdir(), platform, arch });
    assert.equal(result.available, false);
    assert.match(result.reason, new RegExp(platform + "-" + arch));
  }
});

test("the Linux pack holds the runtime and every pinned model file, and is reused once checked", { skip: process.platform === "win32" }, async () => {
  const f = fixture();
  const result = await prepareDictationPack({
    destinationDirectory: f.root,
    platform: "linux",
    arch: "x64",
    fetchImpl: f.fetchImpl,
    extractArchive: f.extractArchive,
    assetManifestPath: f.manifestPath
  });
  assert.equal(result.available, true);
  const pack = path.join(f.root, "dictation");
  for (const name of ["libmoonshine.so", "libonnxruntime.so.1"]) {
    const stats = fs.lstatSync(path.join(pack, "runtime", name));
    assert.ok(stats.isFile() && !stats.isSymbolicLink(), name + " is a regular file");
  }
  assert.equal(fs.readFileSync(path.join(pack, "runtime", "libonnxruntime.so.1"), "utf8"), "onnxruntime");
  for (const [name, bytes] of Object.entries(f.model)) {
    assert.deepEqual(fs.readFileSync(path.join(pack, "model", name)), bytes);
  }
  for (const notice of ["THIRD-PARTY-NOTICES-MOONSHINE.md", "LICENSE-ONNXRUNTIME.txt",
    "THIRD-PARTY-NOTICES-ONNXRUNTIME.txt"]) {
    assert.ok(fs.statSync(path.join(pack, notice)).size > 0, notice + " ships with the runtime");
  }
  assert.equal(result.manifest.files.length, 4);
  assert.ok(verifyExistingPack(pack));

  const count = f.requests.length;
  const again = await prepareDictationPack({
    destinationDirectory: f.root, platform: "linux", arch: "x64",
    fetchImpl: f.fetchImpl, extractArchive: f.extractArchive, assetManifestPath: f.manifestPath
  });
  assert.equal(again.reused, true);
  assert.equal(f.requests.length, count, "a checked pack is not downloaded again");

  fs.appendFileSync(path.join(pack, "model", "encoder.ort"), "x");
  assert.equal(verifyExistingPack(pack), null, "an altered staged file is not reused");
  fs.rmSync(f.root, { recursive: true, force: true });
});

test("macOS and Windows builds link their own runtime library from the static release", async () => {
  for (const [platform, arch, kind, files] of [
    ["darwin", "universal2", "link-macos", ["libmoonshine.dylib"]],
    ["darwin", "arm64", "link-macos", ["libmoonshine.dylib"]],
    ["win32", "x64", "link-windows", ["moonshine.dll", "onnxruntime.dll", "vcruntime140.dll"]]
  ]) {
    const f = withStaticArchives(fixture());
    const calls = [];
    const linker = ({ runtimeDirectory, members }) => {
      calls.push(members.length);
      for (const file of files) fs.writeFileSync(path.join(runtimeDirectory, file), file);
    };
    const result = await prepareDictationPack({
      destinationDirectory: f.root, platform, arch,
      fetchImpl: f.fetchImpl, extractArchive: f.extractArchive, assetManifestPath: f.manifestPath,
      linkers: { [kind]: linker }
    });
    assert.equal(result.available, true, platform + "-" + arch);
    assert.equal(calls.length, 1, "the linker runs once for " + platform + "-" + arch);
    const staged = result.manifest.files.map(entry => entry.path);
    for (const file of files) assert.ok(staged.includes("runtime/" + file), file + " is in the manifest");
    assert.ok(staged.includes("model/encoder.ort"));
    fs.rmSync(f.root, { recursive: true, force: true });
  }
});

test("a linked runtime only exports the functions Brightdesk calls", () => {
  assert.deepEqual([...EXPORTED_FUNCTIONS].sort(), [
    "moonshine_create_stream", "moonshine_free_stream", "moonshine_free_transcriber", "moonshine_get_version",
    "moonshine_load_transcriber_from_files", "moonshine_start_stream", "moonshine_stop_stream",
    "moonshine_transcribe_add_audio_to_stream", "moonshine_transcribe_stream"
  ]);
  // Every function the adapter resolves by name is one the linked library exports.
  const adapter = fs.readFileSync(path.join(__dirname, "..", "native-host", "src", "moonshine.rs"), "utf8");
  const loaded = new Set([...adapter.matchAll(/b"(moonshine_[a-z_]+)\\0"/g)].map(match => match[1]));
  for (const name of loaded) {
    if (!name.startsWith("moonshine_test_")) assert.ok(EXPORTED_FUNCTIONS.includes(name), name);
  }
  assert.ok(loaded.size >= EXPORTED_FUNCTIONS.length);
});

test("a model file that differs from its pin stops the build without retrying", async () => {
  const f = fixture();
  f.served.set("https://example.invalid/model/encoder.ort", Buffer.from("encodex"));
  await assert.rejects(prepareDictationPack({
    destinationDirectory: f.root, platform: "linux", arch: "x64",
    fetchImpl: f.fetchImpl, extractArchive: f.extractArchive, assetManifestPath: f.manifestPath
  }), /encoder\.ort: SHA-256 .* differs from the pinned/);
  assert.equal(f.requests.filter(url => url.endsWith("/encoder.ort")).length, 1);
  fs.rmSync(f.root, { recursive: true, force: true });
});

test("an archive that names a path outside itself is refused", () => {
  assert.throws(() => validateArchiveMemberPaths(["lib/../../etc/passwd"]), /outside itself/);
  assert.throws(() => validateArchiveMemberPaths(["/lib/libmoonshine.so"]), /outside itself/);
  assert.throws(() => validateArchiveMemberPaths(["C:/lib/moonshine.dll"]), /outside itself/);
  validateArchiveMemberPaths(["moonshine-voice/lib/libmoonshine.so"]);
});

test("the speech check counts the spoken words that were written down, in any case or order", () => {
  assert.equal(wordMatch("The quick brown fox.", "the quick brown fox"), 1);
  assert.equal(wordMatch("The quick brown fox", "Quick, brown... the fox!"), 1);
  assert.equal(wordMatch("the quick brown fox", "the quick red dog"), 0.5);
  assert.equal(wordMatch("the the dog", "the dog"), 2 / 3);
  assert.equal(wordMatch("hello", ""), 0);
});
