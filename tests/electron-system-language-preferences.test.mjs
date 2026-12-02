import test from "node:test";
import assert from "node:assert/strict";
import { readPreferredSystemLanguages } from "../adapters/electron/system-language-preferences.mjs";

test("reads the ordered preferred-language list from a ready Electron app", () => {
  const app = {
    isReady: () => true,
    getPreferredSystemLanguages: () => ["fr-CA", "en-US", "zh-Hans-CN"]
  };

  assert.deepEqual(readPreferredSystemLanguages(app), {
    source: "electron",
    languages: ["fr-CA", "en-US", "zh-Hans-CN"]
  });
});

test("does not call the operating-system API before Electron is ready", () => {
  let calls = 0;
  const app = {
    isReady: () => false,
    getPreferredSystemLanguages: () => {
      calls += 1;
      return ["en-AU"];
    }
  };

  assert.throws(() => readPreferredSystemLanguages(app), /after Electron is ready/);
  assert.equal(calls, 0);
});

test("rejects an app object without the preferred-language API", () => {
  assert.throws(
    () => readPreferredSystemLanguages({ isReady: () => true }),
    /getPreferredSystemLanguages/
  );
});

test("rejects malformed API output rather than silently inventing a fallback", () => {
  const app = {
    isReady: () => true,
    getPreferredSystemLanguages: () => "en-AU"
  };

  assert.throws(() => readPreferredSystemLanguages(app), /must return an array/);
});

test("trims empty entries but keeps the original preference order and locale identities", () => {
  const app = {
    isReady: () => true,
    getPreferredSystemLanguages: () => [" en-AU ", "", "kmr", "zh-Hant-TW"]
  };

  assert.deepEqual(readPreferredSystemLanguages(app).languages, [
    "en-AU",
    "kmr",
    "zh-Hant-TW"
  ]);
});

test("rejects non-string language entries", () => {
  const app = {
    isReady: () => true,
    getPreferredSystemLanguages: () => ["en-AU", null]
  };

  assert.throws(() => readPreferredSystemLanguages(app), /must contain only strings/);
});
