import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const inventory = JSON.parse(
  readFileSync(new URL('../data/omnilingual-asr-language-candidates.json', import.meta.url), 'utf8')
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
