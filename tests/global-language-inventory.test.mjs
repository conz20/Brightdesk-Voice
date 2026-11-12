import test from 'node:test';
import assert from 'node:assert/strict';
import { buildGlobalLanguageInventory, gitBlobSha, parseCsv } from '../scripts/build-global-language-inventory.mjs';

const languageCsv = `ID,Name,Macroarea,Latitude,Longitude,Glottocode,ISO639P3code,Level,Countries,Family_ID,Language_ID,Closest_ISO369P3code,First_Year_Of_Documentation,Last_Year_Of_Documentation,Is_Isolate
lang0001,"Spoken, Example",Africa,1.25,2.5,spok1234,spk,language,NG,fami1234,,, , ,true
lang0002,Sign Example,Eurasia,3.5,4.5,sign1234,,language,GB,,,,,,false
fam00001,Example Family,Africa,1,2,fami1234,,family,,,,,,,
dial0001,Example Dialect,Africa,1,2,dial1234,dia,dialect,NG,fami1234,spok1234,dia,,,
`;
const valueCsv = `ID,Language_ID,Parameter_ID,Value,Code_ID,Comment,Source,codeReference
v1,spok1234,category,,category-Spoken_L1_Language,,,
v2,sign1234,category,,category-Sign_Language,,,
v3,fami1234,category,,category-Family,,,
v4,dial1234,category,,category-Dialect,,,
v5,spok1234,aes,,aes-threatened,,,
`;

test('parseCsv preserves quoted commas, doubled quotes, and embedded newlines', () => {
  const rows = parseCsv('Name,Note\nExample,"said ""hello""\nand left"\n');
  assert.deepEqual(rows, [['Name', 'Note'], ['Example', 'said "hello"\nand left']]);
});

test('builds separate spoken and signed language records and excludes family/dialect rows', () => {
  const inventory = buildGlobalLanguageInventory(languageCsv, valueCsv);
  assert.equal(inventory.languages.length, 2);
  assert.deepEqual(inventory.languages.map((item) => item.glottocode), ['sign1234', 'spok1234']);
  assert.equal(inventory.languages[0].modality, 'signed');
  assert.equal(inventory.languages[1].modality, 'spoken');
  assert.equal(inventory.languages[1].name, 'Spoken, Example');
  assert.equal(inventory.languages.some((item) => item.glottocode === 'fami1234'), false);
  assert.equal(inventory.languages.some((item) => item.glottocode === 'dial1234'), false);
});

test('preserves missing ISO codes as null and does not invent BCP 47 tags', () => {
  const inventory = buildGlobalLanguageInventory(languageCsv, valueCsv);
  const signed = inventory.languages.find((item) => item.modality === 'signed');
  assert.equal(signed.iso639_3, null);
  assert.equal(Object.hasOwn(signed, 'bcp47'), false);
});

test('keeps endangerment status separate from recognition support', () => {
  const inventory = buildGlobalLanguageInventory(languageCsv, valueCsv);
  const spoken = inventory.languages.find((item) => item.modality === 'spoken');
  assert.equal(spoken.endangerment_status, 'threatened');
  assert.equal(Object.hasOwn(spoken, 'recognition_status'), false);
});

test('fails when a selected category points to an absent languoid', () => {
  const invalid = valueCsv + 'v6,missing1,category,,category-Spoken_L1_Language,,,\n';
  assert.throws(() => buildGlobalLanguageInventory(languageCsv, invalid), /missing languoid/i);
});

test('fails when one languoid has both spoken and signed categories', () => {
  const invalid = valueCsv + 'v6,spok1234,category,,category-Sign_Language,,,\n';
  assert.throws(() => buildGlobalLanguageInventory(languageCsv, invalid), /multiple modality categories/i);
});

test('fails when the same modality category is repeated for one languoid', () => {
  const invalid = valueCsv + 'v6,spok1234,category,,category-Spoken_L1_Language,,,\n';
  assert.throws(() => buildGlobalLanguageInventory(languageCsv, invalid), /duplicate category/i);
});

test('rejects an unterminated quoted CSV field', () => {
  assert.throws(() => parseCsv('Name,Note\nExample,"unfinished\n'), /unterminated quoted field/i);
});

test('computes the Git SHA-1 blob identity used to pin exact source files', () => {
  assert.equal(gitBlobSha('hello\n'), 'ce013625030ba8dba906f756967f9e9ca394464a');
});

test('committed discovery inventory is source-attributed and never asserts recognizer support', async () => {
  const { readFile } = await import('node:fs/promises');
  const inventory = JSON.parse(await readFile(new URL('../data/global-language-inventory.json', import.meta.url), 'utf8'));
  assert.equal(inventory.source.version, '5.4');
  assert.equal(inventory.source.license, 'CC-BY-4.0');
  assert.equal(inventory.counts.spoken_l1_languages, 7685);
  assert.equal(inventory.counts.sign_languages, 228);
  assert.equal(inventory.counts.total_records, 7913);
  assert.equal(inventory.counts.missing_iso639_3.spoken, 485);
  assert.equal(inventory.counts.missing_iso639_3.signed, 71);
  assert.equal(inventory.languages.length, 7913);
  assert.equal(new Set(inventory.languages.map((item) => item.glottocode)).size, 7913);
  assert.equal(inventory.languages.some((item) => Object.hasOwn(item, 'bcp47')), false);
  assert.equal(inventory.languages.some((item) => Object.hasOwn(item, 'recognition_status')), false);
});

test('validates the committed discovery inventory against its dedicated JSON Schema', async () => {
  const { readFile } = await import('node:fs/promises');
  const inventory = JSON.parse(await readFile(new URL('../data/global-language-inventory.json', import.meta.url), 'utf8'));
  const schema = JSON.parse(await readFile(new URL('../schemas/global-language-inventory.schema.json', import.meta.url), 'utf8'));
  const { validateDocumentAgainstSchema } = await import('../scripts/validate-language-coverage.mjs');

  assert.deepEqual(validateDocumentAgainstSchema(inventory, schema), []);

  const corrupted = structuredClone(inventory);
  corrupted.languages[0].unexpected_field = true;
  assert.ok(
    validateDocumentAgainstSchema(corrupted, schema).some((error) => error.includes('additional property')),
    'Unexpected fields must be rejected by the global discovery schema'
  );
});
