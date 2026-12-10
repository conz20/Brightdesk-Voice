#!/usr/bin/env node
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const OMNILINGUAL_SOURCE = Object.freeze({
  repository: 'https://github.com/facebookresearch/omnilingual-asr',
  commit: '81f51e224ce9e74b02cc2a3eaf21b2d91d743455',
  commitDate: '2025-12-30',
  license: 'Apache-2.0',
  languageIds: {
    path: 'src/omnilingual_asr/models/wav2vec2_llama/lang_ids.py',
    gitBlobSha: '6a3d08684e543c5eab52a12f144d8c2234b10807'
  },
  metrics: {
    path: 'per_language_results_table_7B_llm_asr.csv',
    gitBlobSha: 'a555135c8736a3770d51c8b82a2b9b44529d89aa'
  }
});

const GLOTTOLOG_ATTRIBUTION =
  'Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. Glottolog 5.4. Leipzig: Max Planck Institute for Evolutionary Anthropology.';

export function gitBlobSha1(content) {
  const bytes = Buffer.from(content, 'utf8');
  const header = Buffer.from('blob ' + bytes.length + '\0', 'utf8');
  return createHash('sha1').update(Buffer.concat([header, bytes])).digest('hex');
}

export function parseOmnilingualLanguageIds(pythonSource) {
  if (typeof pythonSource !== 'string') throw new TypeError('Language-ID source must be text.');
  const match = pythonSource.match(/supported_langs\s*:\s*List\[str\]\s*=\s*\[([\s\S]*?)\n\]/);
  if (!match) throw new Error('Could not find the supported_langs list in the pinned upstream source.');

  const values = [];
  const lines = match[1].split(/\r?\n/);
  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const item = trimmed.match(/^"([a-z]{3}_[A-Za-z]{4}(?:_[a-z0-9]{1,8})?)",?$/);
    if (!item) throw new Error('Unexpected language-ID line: ' + trimmed);
    values.push(item[1]);
  }
  if (values.length === 0) throw new Error('The upstream language-ID list is empty.');
  if (new Set(values).size !== values.length) throw new Error('Duplicate upstream language IDs were found.');
  return values;
}

export function parseMetricsCsv(csvText) {
  if (typeof csvText !== 'string') throw new TypeError('Metrics CSV must be text.');
  const lines = csvText.replace(/^\uFEFF/, '').trimEnd().split(/\r?\n/);
  if (lines.shift() !== 'Language,Training Hours,CER') {
    throw new Error('Unexpected Omnilingual per-language metrics CSV header.');
  }

  const metrics = new Map();
  for (const [index, line] of lines.entries()) {
    if (!line.trim()) continue;
    const fields = line.split(',');
    if (fields.length !== 3) throw new Error('Malformed metrics CSV row ' + (index + 2) + '.');
    const [languageId, hoursText, cerText] = fields;
    if (!/^[a-z]{3}_[A-Za-z]{4}(?:_[a-z0-9]{1,8})?$/.test(languageId)) {
      throw new Error('Malformed language identifier in metrics CSV row ' + (index + 2) + '.');
    }
    if (metrics.has(languageId)) throw new Error('Duplicate metrics row for ' + languageId + '.');

    const parseNumber = (value, label) => {
      if (value === '') return null;
      const parsed = Number(value);
      if (!Number.isFinite(parsed) || parsed < 0) {
        throw new Error('Invalid ' + label + ' in metrics row ' + (index + 2) + '.');
      }
      return parsed;
    };

    metrics.set(languageId, {
      trainingHours: parseNumber(hoursText, 'training hours'),
      cerPercent: parseNumber(cerText, 'CER')
    });
  }
  return metrics;
}

export function buildOmnilingualLanguageCandidates(pythonSource, metricsCsv, globalInventory) {
  const ids = parseOmnilingualLanguageIds(pythonSource);
  const metrics = parseMetricsCsv(metricsCsv);

  if (globalInventory?.schema_version !== '1.0.0' ||
      globalInventory?.source?.name !== 'Glottolog' ||
      globalInventory?.source?.version !== '5.4' ||
      !Array.isArray(globalInventory.languages)) {
    throw new Error('Expected the Brightdesk Glottolog 5.4 global language inventory.');
  }

  const byIso6393 = new Map();
  for (const record of globalInventory.languages) {
    if (record.modality !== 'spoken' || !record.iso639_3) continue;
    if (!byIso6393.has(record.iso639_3)) byIso6393.set(record.iso639_3, []);
    byIso6393.get(record.iso639_3).push(record);
  }

  const entries = ids.map((modelId) => {
    const [languageCode, scriptCode, ...variantParts] = modelId.split('_');
    const matchingRecords = byIso6393.get(languageCode) ?? [];
    const exactRecord = matchingRecords.length === 1 ? matchingRecords[0] : null;
    const modelMetrics = metrics.get(modelId) ?? null;

    return {
      model_language_id: modelId,
      source_language_code: languageCode,
      source_script_code: scriptCode,
      source_variant_suffix: variantParts.length > 0 ? variantParts.join('_') : null,
      glottolog_match_status: matchingRecords.length === 1
        ? 'exact-unique-iso-639-3-match'
        : matchingRecords.length === 0
          ? 'no-exact-glottolog-match'
          : 'ambiguous-iso-639-3-match',
      glottolog_language: exactRecord ? {
        glottocode: exactRecord.glottocode,
        name: exactRecord.name,
        endangerment_status: exactRecord.endangerment_status,
        macroareas: exactRecord.macroareas,
        countries: exactRecord.countries,
        is_isolate: exactRecord.is_isolate
      } : null,
      omnilingual_7b_llm_results: modelMetrics ? {
        training_hours: modelMetrics.trainingHours,
        character_error_rate_percent: modelMetrics.cerPercent
      } : null,
      bcp47_tag: null,
      bcp47_mapping_status: 'not-yet-mapped',
      brightdesk_recognition_status: 'upstream-claim-not-brightdesk-verified',
      eligible_for_first_install_auto_selection: false
    };
  });

  const metricIdsNotInLanguageList = [...metrics.keys()].filter((id) => !ids.includes(id));
  const counts = {
    upstream_model_language_ids: entries.length,
    distinct_source_language_codes: new Set(entries.map((entry) => entry.source_language_code)).size,
    distinct_source_language_script_pairs: new Set(
      entries.map((entry) => entry.source_language_code + '_' + entry.source_script_code)
    ).size,
    identifiers_with_model_variant_suffix: entries.filter((entry) => entry.source_variant_suffix !== null).length,
    exact_unique_glottolog_matches: entries.filter((entry) => entry.glottolog_match_status === 'exact-unique-iso-639-3-match').length,
    no_exact_glottolog_match: entries.filter((entry) => entry.glottolog_match_status === 'no-exact-glottolog-match').length,
    ambiguous_glottolog_matches: entries.filter((entry) => entry.glottolog_match_status === 'ambiguous-iso-639-3-match').length,
    entries_without_7b_llm_metric_row: entries.filter((entry) => entry.omnilingual_7b_llm_results === null).length,
    total_7b_llm_metric_rows: metrics.size,
    seven_b_llm_metric_rows_not_in_language_id_list: metricIdsNotInLanguageList.length
  };

  return {
    schema_version: '1.0.0',
    last_reviewed: '2026-12-03',
    inventory_scope: 'Upstream Omnilingual ASR language/script model identifiers; not canonical BCP 47 tags, not a count of distinct human languages, and not Brightdesk verified recognition support.',
    source: {
      project: 'Meta Omnilingual ASR',
      repository: OMNILINGUAL_SOURCE.repository,
      commit: OMNILINGUAL_SOURCE.commit,
      commit_date: OMNILINGUAL_SOURCE.commitDate,
      license: OMNILINGUAL_SOURCE.license,
      license_review_status: 'requires-reconciliation',
      license_review_note: 'The upstream README and repository LICENSE state Apache-2.0, but the pinned lang_ids.py source header contains a BSD-style notice. The repository-level licence statement does not resolve the file-level notice or grant redistribution approval.',
      language_id_source: {
        path: OMNILINGUAL_SOURCE.languageIds.path,
        git_blob_sha: OMNILINGUAL_SOURCE.languageIds.gitBlobSha
      },
      metric_source: {
        path: OMNILINGUAL_SOURCE.metrics.path,
        git_blob_sha: OMNILINGUAL_SOURCE.metrics.gitBlobSha,
        evaluated_model: 'Omnilingual 7B LLM ASR',
        metric: 'character error rate (CER), percent',
        training_hours_definition: 'Upstream-reported training audio hours for the language/model evaluation row'
      },
      enrichment_source: {
        name: 'Glottolog',
        version: '5.4',
        release_date: '2026-11-10',
        license: 'CC-BY-4.0',
        citation: GLOTTOLOG_ATTRIBUTION
      }
    },
    counts,
    mapping_policy: {
      source_identifier_format: 'language-code_script[_upstream-variant]',
      bcp47_tags_assigned: false,
      reason: 'The upstream language/script identifiers are not assumed to be canonical BCP 47 tags. Exact IANA/CLDR mapping, including overlong aliases, extlang preferred values and language distinctions, must be reviewed before creating BCP 47 entries.',
      automatic_installation_allowed: false,
      recognition_status: 'Upstream model-language claim only. No Brightdesk model pack or quality support is approved by this inventory.'
    },
    limitations: [
      'The source model identifiers include multiple script variants and source-specific variant suffixes; they must not be represented as the same number of distinct human languages.',
      'The 7B LLM metrics are specific to the upstream 7B LLM model. They do not predict the quality of the 300M CTC model, streaming models, or Brightdesk’s eventual runtime.',
      'The 7B LLM CSV contains metric rows not represented in the source language-ID list, and some language IDs have no metric row. These differences are retained as counts rather than silently reconciled.',
      'Glottolog enrichment is added only when one spoken Glottolog record has an exact matching ISO 639-3 code. Unmatched or ambiguous codes remain unnamed here rather than being guessed.',
      'Glottolog source classifications and endangerment labels are not Brightdesk recognition-support or quality assessments.',
      'No BCP 47 tag is assigned. Do not use these source IDs directly as a user’s selected locale or system-language auto-detection key.',
      'No model weights or executable files are included.'
    ],
    entries
  };
}

function parseArgs(argv) {
  const result = {};
  for (let index = 0; index < argv.length; index += 1) {
    const flag = argv[index];
    if (flag === '--help' || flag === '-h') return { help: true };
    if (!['--language-ids', '--metrics', '--global-inventory', '--output'].includes(flag)) {
      throw new Error('Unknown argument: ' + flag);
    }
    const value = argv[index + 1];
    if (!value || value.startsWith('--')) throw new Error('Missing value for ' + flag);
    result[flag] = value;
    index += 1;
  }
  for (const flag of ['--language-ids', '--metrics', '--global-inventory', '--output']) {
    if (!result[flag]) throw new Error('Required argument missing: ' + flag);
  }
  return result;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    process.stdout.write('Usage: node scripts/build-omnilingual-asr-language-candidates.mjs --language-ids <lang_ids.py> --metrics <per_language_results.csv> --global-inventory <global-language-inventory.json> --output <candidates.json>\n');
    return;
  }

  const languageIdsSource = readFileSync(resolve(args['--language-ids']), 'utf8');
  const metricsSource = readFileSync(resolve(args['--metrics']), 'utf8');
  const globalInventory = JSON.parse(readFileSync(resolve(args['--global-inventory']), 'utf8'));

  const languageIdsSha = gitBlobSha1(languageIdsSource);
  const metricsSha = gitBlobSha1(metricsSource);
  if (languageIdsSha !== OMNILINGUAL_SOURCE.languageIds.gitBlobSha) {
    throw new Error('Pinned Omnilingual language-ID source SHA mismatch.');
  }
  if (metricsSha !== OMNILINGUAL_SOURCE.metrics.gitBlobSha) {
    throw new Error('Pinned Omnilingual metrics CSV SHA mismatch.');
  }

  const output = buildOmnilingualLanguageCandidates(languageIdsSource, metricsSource, globalInventory);
  const outputPath = resolve(args['--output']);
  writeFileSync(outputPath, JSON.stringify(output, null, 2) + '\n', 'utf8');
  process.stdout.write(
    'Wrote ' + output.counts.upstream_model_language_ids +
    ' language/script identifiers; Glottolog exact matches: ' +
    output.counts.exact_unique_glottolog_matches + '; output: ' + outputPath + '\n'
  );
}

const scriptPath = process.argv[1] ? resolve(process.argv[1]) : '';
if (scriptPath && import.meta.url === pathToFileURL(scriptPath).href) {
  try {
    main();
  } catch (error) {
    process.stderr.write(error.message + '\n');
    process.exitCode = 1;
  }
}
