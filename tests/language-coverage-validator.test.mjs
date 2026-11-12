import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { validateCatalogue } from "../scripts/validate-language-coverage.mjs";

const root = new URL("../", import.meta.url);
const catalogue = JSON.parse(
  readFileSync(new URL("data/language-coverage.json", root), "utf8")
);
const schema = JSON.parse(
  readFileSync(new URL("schemas/language-coverage.schema.json", root), "utf8")
);
const corpusInventory = JSON.parse(
  readFileSync(new URL("data/speech-corpus-inventory.json", root), "utf8")
);

function copyCatalogue() {
  return structuredClone(catalogue);
}

test("accepts the current multilingual starter catalogue", () => {
  assert.deepEqual(validateCatalogue(catalogue, schema), []);
});

test("rejects duplicate BCP 47 language tags", () => {
  const input = copyCatalogue();
  input.languages.push(structuredClone(input.languages[0]));

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("duplicate language tag")));
});

test("rejects a language entry that references an unknown model", () => {
  const input = copyCatalogue();
  input.languages[0].model_ids = ["model-that-does-not-exist"];

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("unknown model")));
});

test("rejects model-claimed coverage when the model does not list that language tag", () => {
  const input = copyCatalogue();
  input.model_profiles.find((model) => model.model_id === "qwen3-asr-0.6b")
    .language_tags = ["en"];

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("does not claim language tag")));
});

test("rejects model language counts that disagree with the explicit tag list", () => {
  const input = copyCatalogue();
  input.model_profiles.find((model) => model.model_id === "qwen3-asr-0.6b")
    .claimed_language_count = 31;

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("claimed_language_count")));
});

test("blocks non-commercial model licences from prototype or distribution approval", () => {
  const input = copyCatalogue();
  input.model_profiles.find((model) => model.model_id === "meta-mms-1b-all")
    .distribution_decision = "prototype-baseline";

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("non-commercial licence")));
});

test("does not allow model language claims alone to mark a language verified", () => {
  const input = copyCatalogue();
  input.languages[0].recognition_status = "verified";

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("requires independent speaker and platform evidence")));
});

test("accepts verified language coverage only with human, corpus, metric, and platform evidence", () => {
  const input = copyCatalogue();
  const model = input.model_profiles.find((entry) => entry.model_id === "qwen3-asr-0.6b");
  model.platform_verification = "verified";
  model.licence_evidence = "independently-reviewed";
  model.distribution_decision = "prototype-baseline";

  input.languages[0].recognition_status = "verified";
  input.languages[0].last_verified = "2026-11-12";
  input.languages[0].verification = {
    human_reviewers: ["reviewer-01", "reviewer-02"],
    evaluation_corpus_id: "public-consented-test-set-v1",
    dataset_rights: "consented",
    metrics: [{ name: "WER", value: 0.08, threshold: 0.12, unit: "ratio" }],
    platform_results: ["Windows x64", "macOS arm64"],
    reviewed_at: "2026-11-12"
  };

  assert.deepEqual(validateCatalogue(input, schema), []);
});


test("accepts the distinct Whisper model-card language and tokenizer counts", () => {
  const model = catalogue.model_profiles.find((entry) =>
    entry.model_id === "openai-whisper-multilingual-family"
  );

  assert.equal(model.claimed_language_count, 98);
  assert.equal(model.language_token_count, 100);
  assert.equal(model.language_tags.length, 100);
  assert.deepEqual(validateCatalogue(catalogue, schema), []);
});

test("rejects a tokenizer language-token count that disagrees with its explicit tag list", () => {
  const input = copyCatalogue();
  const model = input.model_profiles.find((entry) =>
    entry.model_id === "openai-whisper-multilingual-family"
  );
  model.claimed_language_count = 98;
  model.language_token_count = 3;
  model.language_tags = ["en", "fr"];

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("language_token_count")));
});


test("records scripted and spontaneous speech datasets separately from ASR support", () => {
  assert.equal(corpusInventory.corpora.length, 2);
  const scripted = corpusInventory.corpora.find((entry) =>
    entry.corpus_id === "mozilla-common-voice-scripted-v27"
  );
  const spontaneous = corpusInventory.corpora.find((entry) =>
    entry.corpus_id === "mozilla-common-voice-spontaneous-v5"
  );

  assert.equal(scripted.locale_count, 295);
  assert.equal(spontaneous.locale_count, 80);
  assert.equal(corpusInventory.policy.metadata_only, true);
  assert.equal(corpusInventory.policy.no_audio_or_transcripts_included, true);
});

test("keeps unique valid BCP 47 locale identifiers in each research corpus", () => {
  for (const corpus of corpusInventory.corpora) {
    const canonicalTags = corpus.locales.map((entry) =>
      Intl.getCanonicalLocales(entry.tag)[0].toLowerCase()
    );
    assert.equal(corpus.locales.length, corpus.locale_count);
    assert.equal(new Set(canonicalTags).size, canonicalTags.length);
  }
});

test("reproduces research corpus aggregate statistics from per-locale rows", () => {
  for (const corpus of corpusInventory.corpora) {
    const totalHours = Number(corpus.locales.reduce(
      (sum, entry) => sum + entry.total_hours, 0
    ).toFixed(2));
    const validatedHours = Number(corpus.locales.reduce(
      (sum, entry) => sum + entry.validated_hours, 0
    ).toFixed(2));
    const clips = corpus.locales.reduce((sum, entry) => sum + entry.clips, 0);

    assert.equal(totalHours, corpus.aggregate.total_hours);
    assert.equal(validatedHours, corpus.aggregate.validated_hours);
    assert.equal(clips, corpus.aggregate.clips);
  }
});
