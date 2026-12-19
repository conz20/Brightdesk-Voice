"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {
  executableName,
  verifyExistingRuntimeStage,
  prepareNativeHost,
  verifySdk,
  oneDnnCmakeArgs,
  stripMacArchitectureFlags,
  macCompilerFlags,
  stageMacUniversalLibraries,
  ONE_DNN_COMMIT,
  RVC_RUNTIME_COMMIT
} = require("../scripts/prepare-native-host.cjs");

function sdkFixture(platform) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-sdk-test-"));
  const include = path.join(root, "include", "oneapi", "dnnl");
  fs.mkdirSync(include, { recursive: true });
  fs.writeFileSync(path.join(include, "dnnl.hpp"), "// test header");
  if (platform === "win32") {
    fs.mkdirSync(path.join(root, "lib"), { recursive: true });
    fs.mkdirSync(path.join(root, "bin"), { recursive: true });
    fs.writeFileSync(path.join(root, "lib", "dnnl.lib"), "test import lib");
    fs.writeFileSync(path.join(root, "bin", "dnnl.dll"), "test runtime");
  } else if (platform === "darwin") {
    fs.mkdirSync(path.join(root, "lib"), { recursive: true });
    fs.writeFileSync(path.join(root, "lib", "libdnnl.3.dylib"), "test runtime");
  } else {
    fs.mkdirSync(path.join(root, "lib"), { recursive: true });
    fs.writeFileSync(path.join(root, "lib", "libdnnl.so.3"), "test runtime");
  }
  return root;
}


function runtimeStageFixture(platform) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-staged-runtime-"));
  const executable = platform === "win32" ? "brightdesk-voice-native-host.exe" : "brightdesk-voice-native-host";
  const library = platform === "win32" ? "dnnl.dll" : platform === "darwin" ? "libdnnl.3.dylib" : "libdnnl.so.3";
  const names = [executable, library, "LICENSE-ONEDNN.txt", "THIRD-PARTY-PROGRAMS-ONEDNN.txt"];
  const files = names.map(name => {
    const filePath = path.join(directory, name);
    fs.writeFileSync(filePath, "fixture:" + name);
    if (name === executable && platform !== "win32") fs.chmodSync(filePath, 0o755);
    return { name, sha256: require("node:crypto").createHash("sha256").update(fs.readFileSync(filePath)).digest("hex") };
  });
  const manifest = {
    version: 1,
    runtimeRevision: RVC_RUNTIME_COMMIT,
    oneDNNRevision: ONE_DNN_COMMIT,
    platform,
    arch: platform === "darwin" ? "universal2" : "x64",
    files
  };
  fs.writeFileSync(path.join(directory, "voice-runtime-manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
  return { directory, manifest };
}

test("macOS universal packaging reuses the verified universal runtime across both arch passes", () => {
  const fixture = runtimeStageFixture("darwin");
  try {
    const armStage = verifyExistingRuntimeStage({
      destinationDirectory: fixture.directory,
      platform: "darwin",
      arch: "arm64"
    });
    const x64Stage = verifyExistingRuntimeStage({
      destinationDirectory: fixture.directory,
      platform: "darwin",
      arch: "x64"
    });
    assert.ok(armStage);
    assert.ok(x64Stage);
    assert.deepEqual(armStage.manifest, x64Stage.manifest);

    const reused = prepareNativeHost({
      destinationDirectory: fixture.directory,
      platform: "darwin",
      arch: "x64"
    });
    assert.deepEqual(reused.manifest, fixture.manifest);
    assert.equal(reused.executablePath, path.join(fixture.directory, "brightdesk-voice-native-host"));
  } finally {
    fs.rmSync(fixture.directory, { recursive: true, force: true });
  }
});

test("macOS universal stage cache rejects a manifest when a staged binary hash differs", () => {
  const fixture = runtimeStageFixture("darwin");
  try {
    fs.appendFileSync(path.join(fixture.directory, "brightdesk-voice-native-host"), "tamper");
    assert.equal(verifyExistingRuntimeStage({
      destinationDirectory: fixture.directory,
      platform: "darwin",
      arch: "arm64"
    }), null);
  } finally {
    fs.rmSync(fixture.directory, { recursive: true, force: true });
  }
});

test("native host filename is platform-correct", () => {
  assert.equal(executableName("win32"), "brightdesk-voice-native-host.exe");
  assert.equal(executableName("linux"), "brightdesk-voice-native-host");
  assert.equal(executableName("darwin"), "brightdesk-voice-native-host");
});

test("SDK verification requires headers and dynamic runtime on Linux", () => {
  const root = sdkFixture("linux");
  try {
    assert.doesNotThrow(() => verifySdk(root, "linux"));
    fs.rmSync(path.join(root, "lib", "libdnnl.so.3"));
    assert.throws(() => verifySdk(root, "linux"), /dynamic library is missing/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("SDK verification requires import library and DLL on Windows", () => {
  const root = sdkFixture("win32");
  try {
    assert.doesNotThrow(() => verifySdk(root, "win32"));
    fs.rmSync(path.join(root, "lib", "dnnl.lib"));
    assert.throws(() => verifySdk(root, "win32"), /import library/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("SDK verification accepts the staged macOS dylib", () => {
  const root = sdkFixture("darwin");
  try {
    assert.doesNotThrow(() => verifySdk(root, "darwin"));
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("native packaging is pinned to the reviewed source revisions", () => {
  assert.equal(ONE_DNN_COMMIT, "4db284662a37cf46401655b5ee99391d9de52c00");
  assert.equal(RVC_RUNTIME_COMMIT, "5ffc3637f27af1cf74f57394a81a1096106adc48");
});


test("macOS SDK builds discard inherited architecture flags and use only the selected slice", () => {
  assert.equal(
    stripMacArchitectureFlags("-O2 -arch arm64 -arch x86_64 -march=armv8-a -mcpu=apple-m1 -mtune=native -isysroot /sdk"),
    "-O2 -isysroot /sdk"
  );
  assert.equal(
    stripMacArchitectureFlags("-arch x86_64 -Wall -arch arm64"),
    "-Wall"
  );
  assert.equal(
    stripMacArchitectureFlags("-O2 -target x86_64-apple-darwin --target=arm64-apple-darwin -isysroot /sdk"),
    "-O2 -isysroot /sdk"
  );
  assert.equal(stripMacArchitectureFlags(undefined), "");
});

test("macOS C and C++ flags force the selected target architecture", () => {
  assert.equal(
    macCompilerFlags("-O2 -arch x86_64 -mcpu=apple-m1 -isysroot /sdk", "arm64"),
    "-O2 -isysroot /sdk -target arm64-apple-darwin -arch arm64"
  );
  assert.equal(
    macCompilerFlags("-Wall -arch arm64 -march=native", "x64"),
    "-Wall -target x86_64-apple-darwin -arch x86_64"
  );
});

test("macOS oneDNN SDK configuration targets each architecture separately", () => {
  const base = {
    platform: "darwin",
    sourceDirectory: "/source",
    buildDirectory: "/build",
    sdkDirectory: "/sdk"
  };
  const arm64 = oneDnnCmakeArgs({ ...base, targetArchitecture: "arm64" });
  const x64 = oneDnnCmakeArgs({ ...base, targetArchitecture: "x64" });
  assert.ok(arm64.includes("-DCMAKE_OSX_ARCHITECTURES:STRING=arm64"));
  assert.ok(x64.includes("-DCMAKE_OSX_ARCHITECTURES:STRING=x86_64"));
  assert.ok(arm64.includes("-DDNNL_TARGET_ARCH=AARCH64"));
  assert.ok(x64.includes("-DDNNL_TARGET_ARCH=X64"));
  assert.ok(arm64.includes("-DCMAKE_C_COMPILER_TARGET=arm64-apple-darwin"));
  assert.ok(arm64.includes("-DCMAKE_CXX_COMPILER_TARGET=arm64-apple-darwin"));
  assert.ok(x64.includes("-DCMAKE_C_COMPILER_TARGET=x86_64-apple-darwin"));
  assert.ok(x64.includes("-DCMAKE_CXX_COMPILER_TARGET=x86_64-apple-darwin"));
  assert.ok(arm64.includes("-DONEDNN_ARCH_OPT_FLAGS="));
  assert.equal(arm64.some(value => value.includes("x86_64;arm64")), false);
  assert.equal(x64.some(value => value.includes("x86_64;arm64")), false);
  assert.equal(arm64.some(value => value.startsWith("-DDNNL_ENABLE_PRIMITIVE_CPU_ISA=")), false);
  assert.equal(x64.some(value => value.startsWith("-DDNNL_ENABLE_PRIMITIVE_CPU_ISA=")), false);
});

test("Linux x64 keeps the explicit AVX2 CPU build while macOS does not", () => {
  const args = oneDnnCmakeArgs({
    platform: "linux",
    sourceDirectory: "/source",
    buildDirectory: "/build",
    sdkDirectory: "/sdk",
    targetArchitecture: "x64"
  });
  assert.ok(args.includes("-DDNNL_ENABLE_PRIMITIVE_CPU_ISA=AVX2"));
});

test("macOS runtime libraries are combined into universal dylibs", () => {
  const armRoot = sdkFixture("darwin");
  const x64Root = sdkFixture("darwin");
  const destination = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-universal-"));
  const calls = [];
  try {
    const staged = stageMacUniversalLibraries(
      { arm64: armRoot, x64: x64Root },
      destination,
      destination,
      {},
      (program, args) => {
        calls.push({ program, args });
        if (args[0] === "-create") {
          const output = args[args.indexOf("-output") + 1];
          fs.writeFileSync(output, "universal-dylib");
        }
        if (args[1] === "-verify_arch") {
          assert.ok(fs.existsSync(args[0]));
        }
        return "";
      }
    );
    assert.equal(staged.length, 1);
    assert.equal(path.basename(staged[0]), "libdnnl.3.dylib");
    assert.equal(fs.readFileSync(staged[0], "utf8"), "universal-dylib");
    assert.equal(calls.length, 2);
    assert.deepEqual(calls[1].args, [staged[0], "-verify_arch", "arm64", "x86_64"]);
  } finally {
    fs.rmSync(armRoot, { recursive: true, force: true });
    fs.rmSync(x64Root, { recursive: true, force: true });
    fs.rmSync(destination, { recursive: true, force: true });
  }
});

test("macOS universal staging rejects mismatched SDK library sets", () => {
  const armRoot = sdkFixture("darwin");
  const x64Root = sdkFixture("darwin");
  const destination = fs.mkdtempSync(path.join(os.tmpdir(), "brightdesk-voice-universal-"));
  try {
    fs.rmSync(path.join(x64Root, "lib", "libdnnl.3.dylib"));
    assert.throws(
      () => stageMacUniversalLibraries({ arm64: armRoot, x64: x64Root }, destination, destination, {}, () => ""),
      /different dynamic libraries|missing from/
    );
  } finally {
    fs.rmSync(armRoot, { recursive: true, force: true });
    fs.rmSync(x64Root, { recursive: true, force: true });
    fs.rmSync(destination, { recursive: true, force: true });
  }
});
