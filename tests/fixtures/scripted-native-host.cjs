"use strict";

// A real child process that speaks the native-host protocol for lifecycle tests.
// It opens no audio device and runs no model. It is test support, not an engine.
const fs = require("node:fs");
const readline = require("node:readline");

const log = line => fs.appendFileSync(process.env.TEMP, line + " " + process.pid + " " + Date.now() + "\n");
const send = message => process.stdout.write(JSON.stringify({ protocol: 1, ...message }) + "\n");
const behaviour = process.argv[2];

log("start");
process.on("exit", () => log("exit"));
process.on("SIGTERM", () => setTimeout(() => process.exit(0), behaviour === "slow-exit" ? 300 : 0));

send({ type: "ready", runtimeVersion: "test" });
readline.createInterface({ input: process.stdin }).on("line", line => {
  const { requestId, method, payload } = JSON.parse(line);
  const reply = value => send({ type: "response", requestId, ok: true, payload: value });
  const event = (type, eventSequence, extra = {}) => send({
    type: "conversion-event",
    event: { version: 1, sessionId: payload.sessionId, eventSequence, type, ...extra }
  });
  if (method === "listInputDevices") {
    reply({ devices: [{ deviceId: String(process.pid), label: "Test", isSystemDefault: true }] });
  } else if (method === "listOutputDevices") {
    process.exit(3);
  } else if (method === "listLocalModels") {
    setTimeout(() => reply({ models: [] }), 1500);
  } else if (method === "getCapabilities") {
    reply({
      adapterVersion: 1, runtimeVersion: "0.1.0", platform: "linux", architecture: "x86_64",
      dictation: false, voiceConversion: true,
      ...(behaviour === "bad-capabilities" ? { modelPath: "/home/user" } : { hardwareAcceleration: false })
    });
  } else if (method === "startVoiceConversion" && behaviour !== "never-starts") {
    event("started", 1);
    reply({ accepted: true });
  } else if (method === "stopVoiceConversion") {
    // The device was lost just before this stop arrived.
    event("failed", 2, { code: "device-disappeared" });
    send({ type: "response", requestId, ok: false, errorCode: "invalid-session" });
  } else if (method === "cancelVoiceConversion") {
    event("cancelled", 2);
    reply({ cancelled: true });
  }
});
