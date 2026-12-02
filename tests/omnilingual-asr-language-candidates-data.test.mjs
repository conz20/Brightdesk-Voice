import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { validateDocumentAgainstSchema } from '../scripts/validate-language-coverage.mjs';

const inventory = JSON.parse(
  readFileSync(new URL('../data/omnilingual-asr-language-candidates.json', import.meta.url), 'utf8')
);
const schema = JSON.parse(
  readFileSync(new URL('../schemas/omnilingual-asr-language-candidates.schema.json', import.meta.url), 'utf8')
);

test('records the pinned upstream language/script inventory and expected counts', () => {
  assert.equal(inventory.source.commit, '81f51e224ce9e74b02cc2a3eaf21b2d91d743455');
  assert.equal(inventory.counts.upstream_model_language_ids, 1672);
  assert.equal(inventory.entries.length, 1672);
  assert.equal(inventory.counts.distinct_source_language_codes, 1650);
  assert.equal(inventory.counts.distinct_source_language_script_pairs, 1670);
});

test('keeps Glottolog matches and missing records separate', () => {
  assert.equal(inventory.counts.exact_unique_glottolog_matches, 1630);
  assert.equal(inventory.counts.no_exact_glottolog_match, 42);
  assert.equal(inventory.counts.ambiguous_glottolog_matches, 0);
});

test('retains the upstream 7B metric-table discrepancy', () => {
  assert.equal(inventory.counts.total_7b_llm_metric_rows, 1683);
  assert.equal(inventory.counts.entries_without_7b_llm_metric_row, 10);
  assert.equal(inventory.counts.seven_b_llm_metric_rows_not_in_language_id_list, 21);
});

test('does not promote upstream model identifiers into canonical BCP 47 or verified support', () => {
  for (const entry of inventory.entries) {
    assert.equal(entry.bcp47_tag, null);
    assert.equal(entry.bcp47_mapping_status, 'not-yet-mapped');
    assert.equal(entry.brightdesk_recognition_status, 'upstream-claim-not-brightdesk-verified');
    assert.equal(entry.eligible_for_first_install_auto_selection, false);
  }
});

test('requires provenance for every Glottolog language name', () => {
  for (const entry of inventory.entries) {
    if (entry.glottolog_language) {
      assert.ok(entry.glottolog_language.glottocode);
      assert.ok(entry.glottolog_language.name);
      assert.equal(entry.glottolog_match_status, 'exact-unique-iso-639-3-match');
    }
  }
});


test('provides a strict schema with a pinned source definition and nullable Glottolog isolate field', () => {
  assert.equal(schema.$schema, 'https://json-schema.org/draft/2020-12/schema');
  assert.equal(schema.additionalProperties, false);
  assert.equal(schema.properties.source.additionalProperties, false);
  assert.equal(schema.properties.mapping_policy.properties.bcp47_tags_assigned.const, false);
  assert.equal(schema.properties.mapping_policy.properties.automatic_installation_allowed.const, false);

  const entry = schema.properties.entries.items;
  assert.equal(entry.additionalProperties, false);
  assert.deepEqual(entry.properties.bcp47_tag.type, 'null');
  assert.deepEqual(entry.properties.glottolog_language.properties.is_isolate.type, ['boolean', 'null']);
  assert.equal(entry.properties.eligible_for_first_install_auto_selection.const, false);
});

test('reproduces all inventory summary counts from the entry rows', () => {
  assert.equal(new Set(inventory.entries.map((entry) => entry.source_language_code)).size,
    inventory.counts.distinct_source_language_codes);
  assert.equal(new Set(inventory.entries.map((entry) =>
    entry.source_language_code + '_' + entry.source_script_code
  )).size, inventory.counts.distinct_source_language_script_pairs);
  assert.equal(inventory.entries.filter((entry) => entry.source_variant_suffix !== null).length,
    inventory.counts.identifiers_with_model_variant_suffix);
  assert.equal(inventory.entries.filter((entry) =>
    entry.glottolog_match_status === 'exact-unique-iso-639-3-match'
  ).length, inventory.counts.exact_unique_glottolog_matches);
  assert.equal(inventory.entries.filter((entry) =>
    entry.glottolog_match_status === 'no-exact-glottolog-match'
  ).length, inventory.counts.no_exact_glottolog_match);
  assert.equal(inventory.entries.filter((entry) => entry.omnilingual_7b_llm_results === null).length,
    inventory.counts.entries_without_7b_llm_metric_row);
});

test('does not attach signed-language Glottolog records to microphone ASR candidates', () => {
  for (const entry of inventory.entries) {
    if (entry.glottolog_language) {
      assert.ok(entry.glottolog_language.glottocode);
      assert.ok(entry.glottolog_language.name);
      assert.equal(entry.glottolog_match_status, 'exact-unique-iso-639-3-match');
    }
    if (entry.glottolog_match_status !== 'exact-unique-iso-639-3-match') {
      assert.equal(entry.glottolog_language, null);
    }
  }
});


test('keeps the upstream per-file licence notice discrepancy explicitly unresolved', () => {
  assert.equal(inventory.source.license_review_status, 'requires-reconciliation');
  assert.match(inventory.source.license_review_note, /BSD-style/i);
  assert.match(inventory.source.license_review_note, /repository-level/i);
});


test('preserves all upstream variant-suffixed language IDs in the data and strict schema', () => {
  const variants = inventory.entries.filter((entry) => entry.source_variant_suffix !== null);
  assert.equal(variants.length, 4);
  const item = schema.properties.entries.items.properties;
  const idPattern = new RegExp(item.model_language_id.pattern);
  const suffixPattern = new RegExp(item.source_variant_suffix.pattern);
  for (const entry of variants) {
    assert.ok(idPattern.test(entry.model_language_id));
    assert.ok(suffixPattern.test(entry.source_variant_suffix));
    assert.equal(
      entry.model_language_id,
      entry.source_language_code + '_' + entry.source_script_code + '_' + entry.source_variant_suffix
    );
  }
});


test('validates every candidate entry against the complete strict JSON Schema', () => {
  const resolvedSchema = structuredClone(schema);
  resolvedSchema.properties.source.properties.language_id_source =
    resolvedSchema.$defs.upstreamSource;

  assert.deepEqual(validateDocumentAgainstSchema(inventory, resolvedSchema), []);
});


test('preserves upstream CER percentages above 100 without schema clipping', () => {
  const cer = schema.properties.entries.items.properties.omnilingual_7b_llm_results.properties.character_error_rate_percent;
  assert.equal(Object.hasOwn(cer, 'maximum'), false);
  const values = inventory.entries
    .map((entry) => entry.omnilingual_7b_llm_results?.character_error_rate_percent)
    .filter((value) => typeof value === 'number');
  assert.ok(values.some((value) => value > 100));
});
