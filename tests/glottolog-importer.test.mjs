import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";

const importer = fileURLToPath(new URL("../scripts/import-glottolog-inventory.mjs", import.meta.url));
const publisher = fileURLToPath(new URL("../scripts/publish-glottolog-snapshot.mjs", import.meta.url));
const packageJson = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));

test("Glottolog importer has valid Node.js module syntax", () => {
  const result = spawnSync(process.execPath, ["--check", importer], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr || result.stdout);
});

test("Glottolog importer refuses to download without its explicit refresh flag", () => {
  const result = spawnSync(process.execPath, [importer], { encoding: "utf8" });
  assert.equal(result.status, 2);
  assert.match(result.stderr, /Refusing source download/);
});

test("npm refresh command leaves the required confirmation flag to the caller", () => {
  assert.equal(packageJson.scripts["import:glottolog"], "node scripts/import-glottolog-inventory.mjs");
  assert.doesNotMatch(packageJson.scripts["import:glottolog"], /--refresh-glottolog-v5\.4/);
});

test("snapshot publisher has valid Node.js module syntax", () => {
  const result = spawnSync(process.execPath, ["--check", publisher], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr || result.stdout);
});

test("importer stages a replacement instead of deleting the previous snapshot first", () => {
  const source = readFileSync(importer, "utf8");
  assert.match(source, /publishGlottologSnapshot/);
  assert.match(source, /\.\/publish-glottolog-snapshot\.mjs/);
  assert.doesNotMatch(source, /await\s+rm\s*\(\s*dataDirectory/);
});
