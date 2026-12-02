import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import {
  buildOmnilingualClaimsCatalogue,
  extractLanguageScriptIds,
  gitBlobSha1
} from "../scripts/import-omnilingual-language-claims.mjs";

const fixtureSource = `supported_langs = [
    "aae_Latn",
    "aae_Cyrl",
    "zzz_Latn",
]
`;

const inventory = {
  languages: [
    { modality: "spoken", iso639_3: "aae", glottocode: "arbe1236", name: "Arbëreshë Albanian" },
    { modality: "sign", iso639_3: "ase", glottocode: "amer1248", name: "American Sign Language" }
  ]
};

test("extracts distinct language-script pairs and preserves multiple scripts", () => {
  assert.deepEqual(extractLanguageScriptIds(fixtureSource), [
    "aae_Latn",
    "aae_Cyrl",
    "zzz_Latn"
  ]);
});

test("rejects duplicate model language identifiers", () => {
  assert.throws(() => extractLanguageScriptIds(`supported_langs = [
    "zzz_Latn",
    "zzz_Latn",
  ]`), /duplicate/);
});

test("rejects malformed language-script identifiers instead of skipping them", () => {
  assert.throws(() => extractLanguageScriptIds(`supported_langs = [
    "eng-latn",
  ]`), /no valid language\/script identifiers/);
});

test("computes the Git blob SHA-1 over the exact byte payload", () => {
  const bytes = Buffer.from("test\n", "utf8");
  const expected = createHash("sha1")
    .update(Buffer.from(`blob ${bytes.length}\0`))
    .update(bytes)
    .digest("hex");

  assert.equal(gitBlobSha1(bytes), expected);
});

test("builds metadata without promoting source codes or sign languages to BCP 47 support", () => {
  const bytes = Buffer.from(fixtureSource, "utf8");
  const catalogue = buildOmnilingualClaimsCatalogue({
    sourceBytes: bytes,
    glottologInventory: inventory,
    expectedSourceBlobSha1: gitBlobSha1(bytes),
    expectedEntryCount: 3
  });

  assert.equal(catalogue.counts.language_script_entries, 3);
  assert.equal(catalogue.counts.distinct_language_codes, 2);
  assert.equal(catalogue.counts.distinct_script_codes, 2);
  assert.equal(catalogue.counts.glottolog_name_matches, 2);
  assert.equal(catalogue.counts.unmatched_glottolog_names, 1);
  assert.equal(catalogue.entries[0].glottolog_name, "Arbëreshë Albanian");
  assert.equal(catalogue.entries[1].glottolog_name, "Arbëreshë Albanian");
  assert.equal(catalogue.entries[2].glottolog_name, null);
  assert.equal(catalogue.entries[2].name_review_status, "unmatched");
  assert.ok(catalogue.entries.every((entry) => entry.bcp47_tag === null));
  assert.ok(catalogue.entries.every((entry) =>
    entry.brightdesk_recognition_status === "upstream-claimed-not-evaluated"
  ));
});

test("rejects source bytes that fail the pinned Git blob hash", () => {
  assert.throws(() => buildOmnilingualClaimsCatalogue({
    sourceBytes: Buffer.from(fixtureSource, "utf8"),
    glottologInventory: inventory,
    expectedSourceBlobSha1: "0".repeat(40),
    expectedEntryCount: 3
  }), /Git blob SHA-1 mismatch/);
});


test("preserves source-specific model variant suffixes", () => {
  const source = `supported_langs = [
    "ell_Grek_cypr1249",
    "lld_Latn_gherd",
  ]`;
  assert.deepEqual(extractLanguageScriptIds(source), [
    "ell_Grek_cypr1249",
    "lld_Latn_gherd"
  ]);
  const bytes = Buffer.from(source, "utf8");
  const catalogue = buildOmnilingualClaimsCatalogue({
    sourceBytes: bytes,
    glottologInventory: inventory,
    expectedSourceBlobSha1: gitBlobSha1(bytes),
    expectedEntryCount: 2
  });
  assert.equal(catalogue.entries[0].source_variant_suffix, "cypr1249");
  assert.equal(catalogue.entries[1].source_variant_suffix, "gherd");
  assert.equal(catalogue.counts.identifiers_with_variant_suffix, 2);
});
