"use strict";

// Speaks a sentence into the system's default microphone and checks that Brightdesk Voice writes
// it down. CI runs this on a machine whose default microphone is a virtual one fed by `paplay`;
// the speech is synthetic, made with espeak-ng, so no recording of a person is involved.
//
// Usage: node scripts/check-dictation-speech.cjs <native host> <dictation folder> <speech .wav>
//        <playback sink> <expected sentence>

const path = require("node:path");
const { spawn } = require("node:child_process");
const { createNativeVoiceEngineAdapter } = require("../packages/bridge-contract/native-engine.cjs");

const LANGUAGE = "en-US";

function words(text) {
  return text.toLowerCase().replace(/[^a-z' ]+/g, " ").split(/\s+/).filter(Boolean);
}

// The share of the expected words, in any order, that appear in the transcript.
function wordMatch(expected, heard) {
  const wanted = words(expected);
  const available = new Map();
  for (const word of words(heard)) available.set(word, (available.get(word) || 0) + 1);
  let found = 0;
  for (const word of wanted) {
    const count = available.get(word) || 0;
    if (count > 0) {
      found += 1;
      available.set(word, count - 1);
    }
  }
  return wanted.length === 0 ? 0 : found / wanted.length;
}

function play(file, sink) {
  return new Promise((resolve, reject) => {
    const player = spawn("paplay", ["--device=" + sink, file], { stdio: "inherit" });
    player.on("error", reject);
    player.on("close", code => (code === 0 ? resolve() : reject(new Error("paplay exited with " + code))));
  });
}

const pause = ms => new Promise(resolve => setTimeout(resolve, ms));

async function checkDictationSpeech({ hostPath, dictationDirectory, speechFile, sink, expected, minimumMatch = 0.6 }) {
  const engine = createNativeVoiceEngineAdapter({
    executablePath: path.resolve(hostPath),
    dictationDirectory: path.resolve(dictationDirectory),
    environment: process.env
  });
  const events = [];
  try {
    const capabilities = await engine.voiceConversion.getCapabilities();
    if (capabilities.dictation !== true) throw new Error("The host does not report dictation as installed");

    const sessionId = "speech-check-1";
    await engine.start({
      sessionId,
      request: { languageTag: LANGUAGE, device: { kind: "system-default" } },
      emit: event => events.push(event)
    });
    // Let the microphone settle so the first word is not cut off.
    await pause(500);
    await play(speechFile, sink);
    await pause(1500);
    await engine.stop(sessionId);
  } finally {
    await engine.dispose();
  }

  const kinds = events.map(event => event.type);
  if (kinds[0] !== "started" || kinds.at(-1) !== "stopped") {
    throw new Error("Unexpected dictation events: " + kinds.join(", "));
  }
  const finals = events.filter(event => event.type === "final").map(event => event.text);
  const transcript = finals.join(" ").trim();
  const match = wordMatch(expected, transcript);
  const partials = kinds.filter(kind => kind === "partial").length;
  console.log("Partial updates: " + partials + ", final segments: " + finals.length);
  console.log("Expected:   " + expected);
  console.log("Transcript: " + transcript);
  console.log("Word match: " + Math.round(match * 100) + "%");
  if (match < minimumMatch) {
    throw new Error("Only " + Math.round(match * 100) + "% of the spoken words were written down");
  }
  return { transcript, match, partials, finals: finals.length };
}

module.exports = { checkDictationSpeech, wordMatch, words };

if (require.main === module) {
  const [hostPath, dictationDirectory, speechFile, sink, expected] = process.argv.slice(2);
  if (!hostPath || !dictationDirectory || !speechFile || !sink || !expected) {
    console.error("usage: check-dictation-speech.cjs <host> <dictation folder> <speech.wav> <sink> <sentence>");
    process.exit(64);
  }
  checkDictationSpeech({ hostPath, dictationDirectory, speechFile, sink, expected })
    .then(() => console.log("✓ dictation wrote down the spoken sentence"))
    .catch(error => {
      console.error("✗ " + error.message);
      process.exitCode = 1;
    });
}
