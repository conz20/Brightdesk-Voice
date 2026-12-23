"use strict";

// Uses voice conversion in an installed Brightdesk product, through its real windows.
//
//   node scripts/check-installed-product.cjs <program> [arguments for the program]
//
// SYNTHETIC_MODEL       the test model to put in the product's model folder
// VIRTUAL_SPEAKER_FILE  set when virtual audio devices exist: also runs Start and Stop, and
//                       checks that converted audio reached this file

const { execFileSync, spawn } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const PORT = 9333;
const ENGINE = "brightdesk-voice-native-host";
const [program, ...programArguments] = process.argv.slice(2);
const model = process.env.SYNTHETIC_MODEL;
const speaker = process.env.VIRTUAL_SPEAKER_FILE;
if (!program || !model) throw new Error("A program and SYNTHETIC_MODEL are required");

const wait = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));
const step = text => console.log("✓ " + text);

function modelFolder() {
  if (process.platform === "win32") return path.join(process.env.LOCALAPPDATA, "Brightdesk", "Voice", "models");
  const data = process.platform === "darwin"
    ? path.join(os.homedir(), "Library", "Application Support")
    : process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share");
  return path.join(data, "Brightdesk", "Voice", "models");
}

function engineIsRunning() {
  const list = process.platform === "win32"
    ? execFileSync("tasklist", ["/FO", "CSV"], { encoding: "utf8" })
    : execFileSync("ps", ["-A", "-o", "args="], { encoding: "utf8" });
  // Windows shortens long names in this list.
  return list.split("\n").some(line => line.includes(ENGINE.slice(0, 22)));
}

/** Sends one DevTools command and returns its result. */
function send(url, method, params = {}) {
  return new Promise((resolve, reject) => {
    const socket = new WebSocket(url);
    const finish = (settle, value) => {
      clearTimeout(timer);
      socket.close();
      settle(value);
    };
    const timer = setTimeout(() => finish(reject, new Error(method + " timed out")), 15000);
    socket.onopen = () => socket.send(JSON.stringify({ id: 1, method, params }));
    socket.onerror = () => finish(reject, new Error(method + " could not connect"));
    socket.onclose = () => finish(reject, new Error(method + " lost its window"));
    socket.onmessage = message => {
      const reply = JSON.parse(message.data);
      if (reply.id !== 1) return;
      const failure = reply.error?.message || reply.result?.exceptionDetails?.exception?.description;
      if (failure) finish(reject, new Error(failure));
      else finish(resolve, reply.result);
    };
  });
}

async function evaluate(page, expression) {
  const reply = await send(page.webSocketDebuggerUrl, "Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true
  });
  return reply.result.value;
}

async function pageWhere(expression) {
  const response = await fetch(`http://127.0.0.1:${PORT}/json/list`);
  for (const page of await response.json()) {
    if (page.type === "page" && await evaluate(page, expression).catch(() => false)) return page;
  }
  return null;
}

async function until(description, check, seconds = 60) {
  const deadline = Date.now() + seconds * 1000;
  while (Date.now() < deadline) {
    const value = await Promise.resolve().then(check).catch(() => null);
    if (value) return value;
    await wait(300);
  }
  throw new Error("Timed out: " + description);
}

const click = (page, id) => evaluate(page, `document.getElementById("${id}").click()`);
const text = (page, id) => evaluate(page, `document.getElementById("${id}").textContent.trim()`);
const enabled = (page, id) => evaluate(page, `!document.getElementById("${id}").disabled`);
const tick = (page, id) => evaluate(page, `(() => { const box = document.getElementById("${id}"); if (!box.checked) box.click(); return box.checked; })()`);

async function check() {
  fs.mkdirSync(modelFolder(), { recursive: true });
  fs.copyFileSync(model, path.join(modelFolder(), "synthetic.vfrm"));

  const output = [];
  const product = spawn(program, [...programArguments, "--remote-debugging-port=" + PORT], {
    stdio: ["ignore", "pipe", "pipe"]
  });
  product.stdout.on("data", data => output.push(data));
  product.stderr.on("data", data => output.push(data));
  const closed = new Promise(resolve => product.once("close", () => resolve("closed")));

  let voice;
  try {
    const button = `(document.getElementById("manage-voice-conversion") || document.getElementById("voice-conversion-nav"))`;
    const isHome = `document.readyState === "complete" && Boolean(${button})`;
    const isTerms = `document.readyState === "complete" && Boolean(document.getElementById("decline") && document.getElementById("accept"))`;
    const first = await until("the first window", async () => await pageWhere(isTerms) || await pageWhere(isHome));
    if (await evaluate(first, isTerms)) {
      // The Suite has no tick box. On Windows its installer shows the terms instead.
      await evaluate(first, `document.getElementById("agree")?.click()`);
      await until("the accept button", () => enabled(first, "accept"));
      // The window closes while it handles the click, so there may be no reply.
      await click(first, "accept").catch(() => {});
      step("accepted the terms");
    }
    const home = await until("the main window", () => pageWhere(isHome));
    step("opened");
    await wait(1500);
    await evaluate(home, button + ".click()");
    voice = await until("the Voice window", () => pageWhere(`Boolean(document.getElementById("model-message")?.textContent)`));
    step("opened the Voice window");

    await until("the model list", async () => await text(voice, "model-count") === "1 model");
    step("the installed engine read the model");

    // Redrawing the selected model clears both boxes, and a slow machine can still be redrawing
    // after they are ticked, so tick any box that is clear on every try.
    await until("the approve button", async () =>
      await tick(voice, "license-confirmed") &&
      await tick(voice, "voice-confirmed") &&
      await enabled(voice, "approve-model"));
    await click(voice, "approve-model");
    await until("the approval", () => enabled(voice, "start"));
    step("approved the model");

    if (speaker) {
      const heard = () => fs.existsSync(speaker) && fs.readFileSync(speaker).some(byte => byte !== 0);
      await click(voice, "start");
      await until("converted audio at the virtual speaker", heard);
      const status = await text(voice, "status");
      if (status !== "Converting audio locally") throw new Error("Unexpected status: " + status);
      step("Start converted audio from the virtual microphone to the virtual speaker");
      await click(voice, "stop");
      await until("the stopped status", async () => await text(voice, "status") === "Stopped");
      step("Stop ended the session");
    } else {
      console.log("- Start and Stop were not tested: no virtual audio devices were set up");
    }
  } catch (error) {
    if (voice) {
      console.error("Voice window says:", await evaluate(voice, `document.getElementById("status").textContent + " | " + document.getElementById("error").textContent`).catch(String));
    }
    console.error(Buffer.concat(output).toString().slice(-4000));
    product.kill("SIGKILL");
    throw error;
  }

  const browser = await (await fetch(`http://127.0.0.1:${PORT}/json/version`)).json();
  await send(browser.webSocketDebuggerUrl, "Browser.close").catch(() => {});
  if (await Promise.race([closed, wait(30000)]) !== "closed") {
    product.kill("SIGKILL");
    throw new Error("The product did not close");
  }
  await until("the engine to exit with the product", () => !engineIsRunning(), 15);
  step("closed, and the engine closed with it");
}

check().then(() => process.exit(0), error => {
  console.error(error);
  process.exit(1);
});
