"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {
  executableName,
  verifySdk,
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
