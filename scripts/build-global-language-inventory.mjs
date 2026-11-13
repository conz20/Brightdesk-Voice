import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const SOURCE_FILE_BLOBS = Object.freeze({
  languages: 'ae726f85d573b462c0ab95d9c83c63f3e8faa17a',
  values: 'ac9258f5371765310f44bcb883f99bbf3cfe3508'
});

const SOURCE = Object.freeze({
  name: 'Glottolog',
  version: '5.4',
  release_tag: 'v5.4',
  published_date: '2026-11-10',
  citation: 'Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. Glottolog 5.4. Leipzig: Max Planck Institute for Evolutionary Anthropology.',
  license: 'CC-BY-4.0',
  license_url: 'https://creativecommons.org/licenses/by/4.0/',
  doi: 'https://doi.org/10.5281/zenodo.24101243',
  repository_url: 'https://github.com/glottolog/glottolog-cldf',
  release_url: 'https://github.com/glottolog/glottolog-cldf/releases/tag/v5.4',
  file_blob_shas: {
    languages_csv: SOURCE_FILE_BLOBS.languages,
    values_csv: SOURCE_FILE_BLOBS.values
  }
});

const MODALITY_CODES = new Map([
  ['category-Spoken_L1_Language', 'spoken'],
  ['category-Sign_Language', 'signed']
]);
const ENDANGERMENT_CODES = new Set([
  'not_endangered', 'threatened', 'shifting', 'moribund',
  'nearly_extinct', 'extinct'
]);

/** Parse CSV, including quoted commas, escaped quotes, and embedded newlines. */
export function parseCsv(input) {
  if (typeof input !== 'string') throw new TypeError('CSV input must be a string');
  const source = input.charCodeAt(0) === 0xfeff ? input.slice(1) : input;
  const rows = [];
  let row = [];
  let field = '';
  let quoted = false;
  let closedQuote = false;

  for (let index = 0; index < source.length; index += 1) {
    const character = source[index];
    if (quoted) {
      if (character === '"' && source[index + 1] === '"') {
        field += '"';
        index += 1;
      } else if (character === '"') {
        quoted = false;
        closedQuote = true;
      } else {
        field += character;
      }
      continue;
    }
    if (closedQuote && character !== ',' && character !== '\n' && character !== '\r') {
      throw new Error(`Unexpected character after closing CSV quote at offset ${index}`);
    }
    if (character === '"') {
      if (field.length !== 0 || closedQuote) {
        throw new Error(`Unexpected quote in unquoted CSV field at offset ${index}`);
      }
      quoted = true;
    } else if (character === ',') {
      row.push(field);
      field = '';
      closedQuote = false;
    } else if (character === '\n') {
      row.push(field);
      if (row.some((value) => value.length > 0)) rows.push(row);
      row = [];
      field = '';
      closedQuote = false;
    } else if (character === '\r') {
      if (source[index + 1] !== '\n') {
        row.push(field);
        if (row.some((value) => value.length > 0)) rows.push(row);
        row = [];
        field = '';
        closedQuote = false;
      }
    } else {
      field += character;
    }
  }
  if (quoted) throw new Error('Unterminated quoted field in CSV input');
  if (field.length > 0 || row.length > 0 || closedQuote) {
    row.push(field);
    if (row.some((value) => value.length > 0)) rows.push(row);
  }
  return rows;
}

function objectsFromCsv(text, label, requiredColumns) {
  const rows = parseCsv(text);
  if (rows.length < 2) throw new Error(`${label} must contain a header and data rows`);
  const headers = rows[0];
  if (new Set(headers).size !== headers.length) throw new Error(`${label} contains duplicate column names`);
  const missing = requiredColumns.filter((column) => !headers.includes(column));
  if (missing.length) throw new Error(`${label} is missing columns: ${missing.join(', ')}`);
  return rows.slice(1).map((row, index) => {
    if (row.length !== headers.length) {
      throw new Error(`${label} row ${index + 2} has ${row.length} columns; expected ${headers.length}`);
    }
    return Object.fromEntries(headers.map((header, column) => [header, row[column]]));
  });
}

function splitList(value) {
  return value ? [...new Set(value.split(';').map((item) => item.trim()).filter(Boolean))].sort() : [];
}

function nullableBoolean(value, label) {
  if (value === '') return null;
  if (value === 'true') return true;
  if (value === 'false') return false;
  throw new Error(`${label} must be true, false, or empty`);
}

/** Compute Git's SHA-1 blob identity for the supplied UTF-8 text. */
export function gitBlobSha(text) {
  const bytes = Buffer.from(text, 'utf8');
  return createHash('sha1')
    .update(Buffer.from(`blob ${bytes.length}\0`))
    .update(bytes)
    .digest('hex');
}

/** Build a source-derived discovery inventory; never infer BCP 47 or recognition status. */
export function buildGlobalLanguageInventory(languageCsv, valueCsv, { verifySourceHashes = false } = {}) {
  if (verifySourceHashes) {
    const languageSha = gitBlobSha(languageCsv);
    const valuesSha = gitBlobSha(valueCsv);
    if (languageSha !== SOURCE_FILE_BLOBS.languages) {
      throw new Error(`Unexpected languages.csv Git blob SHA: ${languageSha}`);
    }
    if (valuesSha !== SOURCE_FILE_BLOBS.values) {
      throw new Error(`Unexpected values.csv Git blob SHA: ${valuesSha}`);
    }
  }

  const languoids = objectsFromCsv(languageCsv, 'languages.csv', [
    'Name', 'Glottocode', 'ISO639P3code', 'Level', 'Macroarea',
    'Countries', 'Family_ID', 'Is_Isolate'
  ]);
  const values = objectsFromCsv(valueCsv, 'values.csv', [
    'Language_ID', 'Parameter_ID', 'Code_ID'
  ]);
  const languoidById = new Map();

  for (const row of languoids) {
    if (!/^[a-z0-9]{4}[1-9][0-9]{3}$/.test(row.Glottocode)) {
      throw new Error(`Invalid Glottocode: ${row.Glottocode || '(empty)'}`);
    }
    if (languoidById.has(row.Glottocode)) throw new Error(`Duplicate Glottocode: ${row.Glottocode}`);
    languoidById.set(row.Glottocode, row);
  }

  const modalityById = new Map();
  const endangermentById = new Map();
  for (const row of values) {
    if (row.Parameter_ID === 'category' && MODALITY_CODES.has(row.Code_ID)) {
      const modality = MODALITY_CODES.get(row.Code_ID);
      const id = row.Language_ID;
      if (!id) throw new Error(`Missing Language_ID for category ${row.Code_ID}`);
      if (modalityById.has(id)) {
        const previous = modalityById.get(id);
        throw new Error(previous === modality
          ? `Duplicate category assignment: ${id}`
          : `Multiple modality categories assigned: ${id}`);
      }
      modalityById.set(id, modality);
    }
    if (row.Parameter_ID === 'aes') {
      const id = row.Language_ID;
      const status = row.Code_ID.startsWith('aes-') ? row.Code_ID.slice(4) : '';
      if (!ENDANGERMENT_CODES.has(status)) throw new Error(`Unknown endangerment status for ${id}: ${row.Code_ID}`);
      if (endangermentById.has(id)) throw new Error(`Duplicate endangerment status: ${id}`);
      endangermentById.set(id, status);
    }
  }

  const languages = [];
  for (const [id, modality] of modalityById) {
    const source = languoidById.get(id);
    if (!source) throw new Error(`Selected category refers to missing languoid: ${id}`);
    if (source.Level !== 'language') throw new Error(`Expected language-level record for ${id}; got ${source.Level}`);
    if (!source.Name.trim()) throw new Error(`Missing name for ${id}`);
    const iso = source.ISO639P3code.trim();
    if (iso && !/^[a-z]{3}$/.test(iso)) throw new Error(`Invalid ISO 639-3 code for ${id}: ${iso}`);
    languages.push({
      glottocode: id,
      name: source.Name,
      modality,
      iso639_3: iso || null,
      macroareas: splitList(source.Macroarea),
      countries: splitList(source.Countries),
      family_id: source.Family_ID || null,
      is_isolate: nullableBoolean(source.Is_Isolate, `Is_Isolate for ${id}`),
      endangerment_status: endangermentById.get(id) || 'not-classified'
    });
  }
  languages.sort((left, right) => left.glottocode < right.glottocode ? -1 : left.glottocode > right.glottocode ? 1 : 0);

  const counts = {
    cldf_languoid_rows: languoids.length,
    cldf_value_rows: values.length,
    total_records: languages.length,
    spoken_l1_languages: languages.filter((item) => item.modality === 'spoken').length,
    sign_languages: languages.filter((item) => item.modality === 'signed').length,
    missing_iso639_3: {
      spoken: languages.filter((item) => item.modality === 'spoken' && item.iso639_3 === null).length,
      signed: languages.filter((item) => item.modality === 'signed' && item.iso639_3 === null).length
    },
    endangerment_status: { spoken: {}, signed: {} }
  };
  for (const item of languages) {
    const countsByStatus = counts.endangerment_status[item.modality];
    countsByStatus[item.endangerment_status] = (countsByStatus[item.endangerment_status] || 0) + 1;
  }

  return {
    schema_version: '1.0.0',
    inventory_scope: 'Glottolog 5.4 source-classified spoken L1 and sign-language discovery records; not a claim of complete language coverage or speech-recognition support',
    source: { ...SOURCE },
    counts,
    limitations: [
      'This source-derived discovery inventory is not a complete list of every language, variety, dialect, or sign language in the world.',
      'Glottolog category membership and endangerment values are source classifications, not Brightdesk speech-recognition quality or support assessments.',
      'Glottocodes are primary identifiers. ISO 639-3 is retained only where Glottolog supplies it; missing values remain null. No BCP 47 tags are inferred.',
      'Spoken and signed languages are separated. Sign-language records require a separate visual-language architecture and are not microphone-ASR coverage.',
      'The source category Spoken L1 Language includes records with an extinct endangerment classification.'
    ],
    languages
  };
}

function parseArgs(argv) {
  const output = {};
  for (let index = 0; index < argv.length; index += 1) {
    const key = argv[index];
    if (key === '--help' || key === '-h') return { help: true };
    if (!['--languages', '--values', '--output'].includes(key)) throw new Error(`Unknown argument: ${key}`);
    const value = argv[index + 1];
    if (!value || value.startsWith('--')) throw new Error(`Missing value for ${key}`);
    output[key] = value;
    index += 1;
  }
  for (const key of ['--languages', '--values', '--output']) {
    if (!output[key]) throw new Error(`Required argument missing: ${key}`);
  }
  return output;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    process.stdout.write('Usage: node scripts/build-global-language-inventory.mjs --languages <languages.csv> --values <values.csv> --output <inventory.json>\n');
    return;
  }
  const inventory = buildGlobalLanguageInventory(
    readFileSync(resolve(args['--languages']), 'utf8'),
    readFileSync(resolve(args['--values']), 'utf8'),
    { verifySourceHashes: true }
  );
  const outputPath = resolve(args['--output']);
  writeFileSync(outputPath, `${JSON.stringify(inventory, null, 2)}\n`, 'utf8');
  process.stdout.write(`Wrote ${inventory.counts.total_records} records (${inventory.counts.spoken_l1_languages} spoken, ${inventory.counts.sign_languages} signed) to ${outputPath}\n`);
}

const scriptPath = process.argv[1] ? resolve(process.argv[1]) : '';
if (scriptPath && import.meta.url === pathToFileURL(scriptPath).href) {
  try {
    main();
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  }
}
