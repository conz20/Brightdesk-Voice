"use strict";

// Runs the Rust test that converts audio with the real engine and a synthetic model.
// It uses the oneDNN SDK that prepare-native-host.cjs has just built on this machine.

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

function builtSdk() {
  const workspaces = fs.readdirSync(os.tmpdir())
    .filter(name => name.startsWith("brightdesk-voice-onednn-"))
    .map(name => path.join(os.tmpdir(), name, "sdk-" + process.arch))
    .filter(directory => fs.existsSync(directory));
  if (workspaces.length !== 1) throw new Error("Expected one built oneDNN SDK, found " + workspaces.length);
  return workspaces[0];
}

const sdk = process.env.VOCAL_CPU_ONEDNN_ROOT || builtSdk();
const [variable, folder] = {
  win32: ["PATH", "bin"],
  darwin: ["DYLD_LIBRARY_PATH", "lib"],
  linux: ["LD_LIBRARY_PATH", "lib"]
}[process.platform];
const environment = { ...process.env, VOCAL_CPU_ONEDNN_ROOT: sdk };
// Windows may call the variable "Path"; reuse the existing name.
const name = Object.keys(environment).find(key => key.toUpperCase() === variable) || variable;
environment[name] = [path.join(sdk, folder), environment[name]].filter(Boolean).join(path.delimiter);

const test = "rvc_conversion::tests::the_real_engine_loads_a_model_and_converts_audio";
const result = spawnSync("cargo", [
  "test", "--manifest-path", path.join(__dirname, "..", "native-host", "Cargo.toml"),
  "--features", "rvc-cpu", "--locked", "--", "--exact", test
], { env: environment, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
if (result.error) throw result.error;
process.stdout.write(result.stdout);
// Cargo also succeeds when no test matches the name.
if (result.status !== 0 || !result.stdout.includes("1 passed")) process.exit(1);
