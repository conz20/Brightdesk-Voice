import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";

const inventory = JSON.parse(
  readFileSync(new URL("../data/glottolog-languoid-inventory.json", import.meta.url), "utf8")
);
const schema = JSON.parse(
  readFileSync(new URL("../schemas/glottolog-languoid-inventory.schema.json", import.meta.url), "utf8")
);

test("records the exact Glottolog 5.4 source and CC BY 4.0 attribution", () => {
  assert.equal(inventory.source.dataset, "Glottolog 5.4");
  assert.equal(inventory.source.license, "CC BY 4.0");
  assert.match(inventory.source.citation, /Glottolog 5\.4/);
  assert.equal(inventory.source.source_files.length, 2);
  assert.ok(inventory.source.source_files.every((file) => /^[a-f0-9]{40}$/.test(file.git_blob_sha1)));
});

test("contains all 27,275 uniquely identified Glottolog languoids", () => {
  assert.equal(inventory.records.length, 27275);
  assert.equal(inventory.counts.record_count, 27275);
  const ids = inventory.records.map((record) => record.glottocode);
  assert.equal(new Set(ids).size, ids.length);
  assert.ok(ids.every((id) => /^[a-z0-9]{4}[1-9][0-9]{3}$/.test(id)));
});

test("reconciles Glottolog level and category totals", () => {
  const levels = Object.groupBy(inventory.records, (record) => record.level);
  const categories = Object.groupBy(inventory.records, (record) => record.category);
  for (const [level, expected] of Object.entries(inventory.counts.level_counts)) {
    assert.equal(levels[level]?.length ?? 0, expected, `Unexpected ${level} total`);
  }
  for (const [category, expected] of Object.entries(inventory.counts.category_counts)) {
    assert.equal(categories[category]?.length ?? 0, expected, `Unexpected ${category} total`);
  }
  assert.equal(inventory.counts.spoken_l1_language_count, categories["Spoken L1 Language"].length);
  assert.equal(inventory.counts.sign_language_count, categories["Sign Language"].length);
  assert.equal(inventory.counts.dialect_count, levels.dialect.length);
});

test("keeps spoken languages, sign languages, dialects and families distinct", () => {
  assert.ok(inventory.records.some((record) => record.category === "Spoken L1 Language"));
  assert.ok(inventory.records.some((record) => record.category === "Sign Language"));
  assert.ok(inventory.records.some((record) => record.level === "dialect"));
  assert.ok(inventory.records.some((record) => record.level === "family"));
  assert.notEqual(inventory.counts.spoken_l1_language_count, inventory.counts.sign_language_count);
});

test("preserves family and parent-language references", () => {
  const ids = new Set(inventory.records.map((record) => record.glottocode));
  for (const record of inventory.records) {
    assert.ok(record.name.trim().length > 0, `Missing name for ${record.glottocode}`);
    if (record.family_glottocode) assert.ok(ids.has(record.family_glottocode));
    if (record.parent_language_glottocode) assert.ok(ids.has(record.parent_language_glottocode));
  }
});

test("does not copy ISO 639-3 codes or claim BCP 47 support", () => {
  assert.ok(!JSON.stringify(inventory).match(/ISO639P3code|Closest_ISO369P3code|iso639-?3/i));
  for (const record of inventory.records) {
    assert.ok(!("bcp47" in record));
    assert.ok(!("language_tag" in record));
    assert.ok(!("supported" in record));
  }
});

test("has a strict JSON Schema with the expected record constraints", () => {
  assert.equal(schema.$schema, "https://json-schema.org/draft/2020-12/schema");
  assert.equal(schema.properties.records.items.additionalProperties, false);
  assert.deepEqual(schema.properties.records.items.required, ["glottocode", "name", "level", "category"]);
  assert.equal(schema.properties.records.items.properties.level.enum.join(","), "family,language,dialect");
});
