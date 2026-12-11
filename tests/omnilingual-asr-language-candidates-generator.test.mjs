import test from 'node:test';
import assert from 'node:assert/strict';
import {
  buildOmnilingualLanguageCandidates,
  gitBlobSha1,
  OMNILINGUAL_SOURCE,
  parseMetricsCsv,
  parseOmnilingualLanguageIds
} from '../scripts/build-omnilingual-asr-language-candidates.mjs';

const globalInventory = {
  schema_version: '1.0.0',
  source: { name: 'Glottolog', version: '5.4' },
  languages: [
    {
      glottocode: 'lang1234',
      name: 'Example Language',
      modality: 'spoken',
      iso639_3: 'aaa',
      endangerment_status: 'threatened',
      macroareas: ['Africa'],
      countries: ['XX'],
      is_isolate: false
    },
    {
      glottocode: 'sign1234',
      name: 'Example Sign Language',
      modality: 'signed',
      iso639_3: 'bbb',
      endangerment_status: 'not-classified',
      macroareas: ['Africa'],
      countries: ['XX'],
      is_isolate: true
    },
    {
      glottocode: 'lang5678',
      name: 'Second Example',
      modality: 'spoken',
      iso639_3: 'ccc',
      endangerment_status: 'not_endangered',
      macroareas: ['Eurasia'],
      countries: ['YY'],
      is_isolate: false
    }
  ]
};

const idsSource = [
  'from typing import List',
  '',
  'supported_langs: List[str] = [',
  '    "aaa_Latn",',
  '    "bbb_Cyrl",',
  '    "ccc_Arab_extra123",',
  ']'
].join('\n');

const metricsCsv = [
  'Language,Training Hours,CER',
  'aaa_Latn,12.5,8.1',
  'bbb_Cyrl,3.0,',
  'ddd_Latn,1.0,2.0'
].join('\n');

test('parses source language identifiers without changing their source labels', () => {
  assert.deepEqual(parseOmnilingualLanguageIds(idsSource), [
    'aaa_Latn',
    'bbb_Cyrl',
    'ccc_Arab_extra123'
  ]);
});

test('rejects duplicate or malformed source language identifiers', () => {
  assert.throws(() => parseOmnilingualLanguageIds(
    'supported_langs: List[str] = [\n "aaa_Latn",\n "aaa_Latn",\n]'
  ), /Duplicate/);
  assert.throws(() => parseOmnilingualLanguageIds(
    'supported_langs: List[str] = [\n "a_Latn",\n]'
  ), /Unexpected/);
});

test('preserves missing CSV metrics and reports unlisted metric rows', () => {
  const parsed = parseMetricsCsv(metricsCsv);
  assert.deepEqual(parsed.get('bbb_Cyrl'), { trainingHours: 3, cerPercent: null });
  assert.ok(parsed.has('ddd_Latn'));
});

test('rejects duplicate and malformed metrics rows', () => {
  assert.throws(() => parseMetricsCsv(
    'Language,Training Hours,CER\naaa_Latn,1,2\naaa_Latn,3,4'
  ), /Duplicate/);
  assert.throws(() => parseMetricsCsv(
    'Language,Training Hours,CER\naaa_Latn,invalid,2'
  ), /Invalid/);
});

test('enriches only exact unique spoken ISO 639-3 matches', () => {
  const result = buildOmnilingualLanguageCandidates(idsSource, metricsCsv, globalInventory);
  assert.equal(result.counts.upstream_model_language_ids, 3);
  assert.equal(result.counts.exact_unique_glottolog_matches, 2);
  assert.equal(result.counts.no_exact_glottolog_match, 1);

  const spoken = result.entries.find((entry) => entry.model_language_id === 'aaa_Latn');
  assert.equal(spoken.glottolog_language.name, 'Example Language');

  const sign = result.entries.find((entry) => entry.model_language_id === 'bbb_Cyrl');
  assert.equal(sign.glottolog_language, null);
  assert.equal(sign.glottolog_match_status, 'no-exact-glottolog-match');
});

test('never guesses a BCP 47 tag or allows automatic first-install selection', () => {
  const result = buildOmnilingualLanguageCandidates(idsSource, metricsCsv, globalInventory);
  for (const entry of result.entries) {
    assert.equal(entry.bcp47_tag, null);
    assert.equal(entry.bcp47_mapping_status, 'not-yet-mapped');
    assert.equal(entry.eligible_for_first_install_auto_selection, false);
  }
});

test('keeps source variant suffixes separate from language and script', () => {
  const result = buildOmnilingualLanguageCandidates(idsSource, metricsCsv, globalInventory);
  const entry = result.entries.find((item) => item.model_language_id === 'ccc_Arab_extra123');
  assert.equal(entry.source_language_code, 'ccc');
  assert.equal(entry.source_script_code, 'Arab');
  assert.equal(entry.source_variant_suffix, 'extra123');
});

test('computes Git blob SHA-1 using Git object framing', () => {
  assert.equal(gitBlobSha1('test\n'), '9daeafb9864cf43055ae93beb0afd6c7d144bfa4');
});


test('does not treat the repository-level Apache licence as resolving a source-file notice conflict', () => {
  const result = buildOmnilingualLanguageCandidates(idsSource, metricsCsv, globalInventory);
  assert.equal(result.source.license_review_status, 'requires-reconciliation');
  assert.match(result.source.license_review_note, /BSD-style/i);
});


test('emits the current review date and schema-compatible snake-case source hashes', () => {
  const result = buildOmnilingualLanguageCandidates(idsSource, metricsCsv, globalInventory);
  assert.equal(result.last_reviewed, '2026-12-03');
  assert.equal(result.source.language_id_source.git_blob_sha, OMNILINGUAL_SOURCE.languageIds.gitBlobSha);
  assert.equal(result.source.metric_source.git_blob_sha, OMNILINGUAL_SOURCE.metrics.gitBlobSha);
  assert.equal(Object.hasOwn(result.source.language_id_source, 'gitBlobSha'), false);
  assert.equal(Object.hasOwn(result.source.metric_source, 'gitBlobSha'), false);
});
