import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

const importer = fileURLToPath(new URL("../scripts/import-glottolog-inventory.mjs", import.meta.url));

test("Glottolog importer has valid Node.js module syntax", () => {
  const result = spawnSync(process.execPath, ["--check", importer], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr || result.stdout);
});

test("Glottolog importer refuses to download without its explicit refresh flag", () => {
  const result = spawnSync(process.execPath, [importer], { encoding: "utf8" });
  assert.equal(result.status, 2);
  assert.match(result.stderr, /Refusing source download/);
});
