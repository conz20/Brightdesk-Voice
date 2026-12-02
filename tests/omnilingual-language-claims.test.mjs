import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { validateOmnilingualClaims } from "../scripts/validate-omnilingual-language-claims.mjs";

const root = new URL("../", import.meta.url);
const catalogue = JSON.parse(
  readFileSync(new URL("data/omnilingual-asr-language-claims.json", root), "utf8")
);
const schema = JSON.parse(
  readFileSync(new URL("schemas/omnilingual-asr-language-claims.schema.json", root), "utf8")
);

function copyCatalogue() {
  return structuredClone(catalogue);
}

test("accepts the pinned Omnilingual ASR research inventory", () => {
  assert.deepEqual(validateOmnilingualClaims(catalogue, schema), []);
});

test("contains the full pinned set of distinct upstream language-script identifiers", () => {
  assert.equal(catalogue.source.model_family, "wav2vec2_llama");
  assert.equal(catalogue.entries.length, 1672);
  assert.equal(new Set(catalogue.entries.map((entry) => entry.model_language_id)).size, 1672);
  assert.equal(new Set(catalogue.entries.map((entry) => entry.upstream_language_code)).size, 1650);
  assert.equal(new Set(catalogue.entries.map((entry) => entry.script_code)).size, 32);
  assert.equal(catalogue.counts.identifiers_with_variant_suffix, 4);
  assert.deepEqual(catalogue.entries.filter((entry) => entry.source_variant_suffix !== null).map((entry) => entry.model_language_id), [
    "ell_Grek_cypr1249", "lld_Latn_gherd", "lld_Latn_valbadia", "roh_Latn_surs1244"
  ]);
});

test("does not publish upstream model identifiers as BCP 47 tags or verified support", () => {
  for (const entry of catalogue.entries) {
    assert.equal(entry.bcp47_tag, null);
    assert.equal(entry.brightdesk_recognition_status, "upstream-claimed-not-evaluated");
  }
});

test("rejects duplicate language-script identifiers", () => {
  const input = copyCatalogue();
  input.entries.push(structuredClone(input.entries[0]));

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("duplicate model_language_id")));
});

test("rejects counts that do not match the source entries", () => {
  const input = copyCatalogue();
  input.counts.distinct_language_codes -= 1;

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("distinct_language_codes")));
});

test("rejects a fabricated or premature BCP 47 mapping", () => {
  const input = copyCatalogue();
  input.entries[0].bcp47_tag = "aae-Latn";

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("bcp47_tag must remain null")));
});

test("rejects an entry marked as Brightdesk verified based only on an upstream claim", () => {
  const input = copyCatalogue();
  input.entries[0].brightdesk_recognition_status = "verified";

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("must remain upstream-claimed-not-evaluated")));
});

test("rejects a language identifier whose script suffix disagrees with its record", () => {
  const input = copyCatalogue();
  input.entries[0].model_language_id = "aae_Cyrl";

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("does not match its language and script fields")));
});

test("keeps model-code names and unmatched discovery names explicitly reviewable", () => {
  const input = copyCatalogue();
  const matched = input.entries.find((entry) => entry.glottolog_name !== null);
  const unmatched = input.entries.find((entry) => entry.glottolog_name === null);

  matched.name_review_status = "approved";
  unmatched.name_review_status = "source-name-needs-community-review";

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("name_review_status")));
});

test("requires the upstream licensing notice discrepancy to remain open", () => {
  const input = copyCatalogue();
  input.source.licence_review_status = "approved";

  const errors = validateOmnilingualClaims(input, schema);
  assert.ok(errors.some((error) => error.includes("licence_review_status")));
});
