import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
const manifest=JSON.parse(readFileSync(new URL("../data/glottolog-languoid-inventory.json",import.meta.url),"utf8"));
const schema=JSON.parse(readFileSync(new URL("../schemas/glottolog-languoid-inventory.schema.json",import.meta.url),"utf8"));
const records=manifest.record_files.flatMap(file=>{
 const rows=JSON.parse(readFileSync(new URL("../"+file.path,import.meta.url),"utf8"));
 assert.equal(rows.length,file.record_count,file.path);
 return rows;
});
test("records Glottolog 5.4 attribution and CC BY 4.0",()=>{
 assert.equal(manifest.source.dataset,"Glottolog 5.4");assert.equal(manifest.source.license,"CC BY 4.0");
 assert.match(manifest.source.citation,/Glottolog 5\.4/);assert.equal(manifest.source.source_files.length,2);
 assert.ok(manifest.source.source_files.every(f=>/^[a-f0-9]{40}$/.test(f.git_blob_sha1)));
});
test("contains all 27,275 unique Glottolog languoids",()=>{
 assert.equal(records.length,27275);const ids=records.map(r=>r.glottocode);
 assert.equal(new Set(ids).size,ids.length);assert.ok(ids.every(id=>/^[a-z0-9]{4}[1-9][0-9]{3}$/.test(id)));
});
test("reconciles Glottolog levels and categories",()=>{
 const levels=Object.groupBy(records,r=>r.level),categories=Object.groupBy(records,r=>r.category);
 for(const [k,v] of Object.entries(manifest.counts.level_counts))assert.equal(levels[k]?.length??0,v,k);
 for(const [k,v] of Object.entries(manifest.counts.category_counts))assert.equal(categories[k]?.length??0,v,k);
 assert.equal(manifest.counts.spoken_l1_language_count,categories.Spoken_L1_Language.length);
 assert.equal(manifest.counts.sign_language_count,categories.Sign_Language.length);
 assert.equal(manifest.counts.dialect_count,levels.dialect.length);
});
test("keeps spoken, sign, dialect and family records distinct",()=>{
 assert.ok(records.some(r=>r.category==="Spoken_L1_Language"));assert.ok(records.some(r=>r.category==="Sign_Language"));
 assert.ok(records.some(r=>r.level==="dialect"));assert.ok(records.some(r=>r.level==="family"));
});
test("preserves family and parent-language links",()=>{
 const ids=new Set(records.map(r=>r.glottocode));
 for(const r of records){assert.ok(r.name.trim(),r.glottocode);if(r.family_glottocode)assert.ok(ids.has(r.family_glottocode));if(r.parent_language_glottocode)assert.ok(ids.has(r.parent_language_glottocode));}
});
test("does not copy ISO 639-3 or claim BCP 47 or recognizer support",()=>{
 for(const r of records){assert.ok(!("bcp47" in r));assert.ok(!("language_tag" in r));assert.ok(!("supported" in r));}
 assert.ok(!manifest.source.transformation.includes("ISO639P3code"));
});
test("defines a strict manifest and record schema",()=>{
 assert.equal(schema.$schema,"https://json-schema.org/draft/2020-12/schema");
 assert.equal(schema.additionalProperties,false);assert.equal(schema.$defs.record.additionalProperties,false);
 assert.deepEqual(schema.$defs.record.required,["glottocode","name","level","category"]);
});
