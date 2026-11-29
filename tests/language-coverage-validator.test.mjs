import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { validateCatalogue, validateDocumentAgainstSchema } from "../scripts/validate-language-coverage.mjs";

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


test("every integer field in the published schema is bounded to JavaScript safe integers", () => {
  const visit = (node, location = "$") => {
    if (!node || typeof node !== "object") return;
    const type = node.type;
    if (type === "integer" || (Array.isArray(type) && type.includes("integer"))) {
      assert.equal(
        node.maximum,
        Number.MAX_SAFE_INTEGER,
        location + " must declare the JavaScript safe-integer maximum"
      );
    }
    if (Array.isArray(node)) {
      node.forEach((value, index) => visit(value, location + "[" + index + "]"));
    } else {
      for (const [key, value] of Object.entries(node)) {
        visit(value, location + "." + key);
      }
    }
  };
  visit(schema);
});

test("accepts the current multilingual starter catalogue", () => {
  assert.deepEqual(validateCatalogue(catalogue, schema), []);
});

test("rejects integer values outside JavaScript's safe integer range", () => {
  const integerSchema = {
    type: "object",
    required: ["count"],
    properties: {
      count: { type: "integer" }
    }
  };

  for (const count of [Number.MAX_SAFE_INTEGER + 1, Number.MIN_SAFE_INTEGER - 1]) {
    const errors = validateDocumentAgainstSchema({ count }, integerSchema);
    assert.ok(
      errors.some((error) => error.includes("$.count: expected type integer")),
      "Unsafe integer must be rejected: " + count
    );
  }
});

test("accepts both safe integer boundaries", () => {
  const integerSchema = { type: ["integer", "null"] };

  assert.deepEqual(
    validateDocumentAgainstSchema(Number.MAX_SAFE_INTEGER, integerSchema),
    []
  );
  assert.deepEqual(
    validateDocumentAgainstSchema(Number.MIN_SAFE_INTEGER, integerSchema),
    []
  );
  assert.deepEqual(validateDocumentAgainstSchema(null, integerSchema), []);
});

test("rejects unsafe numeric counts in the real language coverage schema", () => {
  const input = copyCatalogue();
  input.model_profiles[0].parameter_count = Number.MAX_SAFE_INTEGER + 1;

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) =>
    error.includes("parameter_count: expected type integer or null")
  ));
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
  for (const modelId of ["qwen3-asr-0.6b", "qwen3-asr-1.7b"]) {
    const model = input.model_profiles.find((entry) => entry.model_id === modelId);
    model.language_tags = ["en"];
    model.claimed_language_count = 1;
  }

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
  input.languages.find((entry) => entry.tag === "en").recognition_status = "verified";

  const errors = validateCatalogue(input, schema);
  assert.ok(errors.some((error) => error.includes("requires independent speaker and platform evidence")));
});

test("accepts verified language coverage only with human, corpus, metric, and platform evidence", () => {
  const input = copyCatalogue();
  const model = input.model_profiles.find((entry) => entry.model_id === "qwen3-asr-0.6b");
  model.platform_verification = "verified";
  model.licence_evidence = "independently-reviewed";
  model.distribution_decision = "prototype-baseline";

  const language = input.languages.find((entry) =>
    Array.isArray(entry.model_ids) &&
    entry.model_ids.includes(model.model_id) &&
    model.language_tags.includes(entry.tag)
  );
  assert.ok(language, "the verification fixture must use a language claimed by the selected model");

  language.recognition_status = "verified";
  language.last_verified = "2026-11-12";
  language.verification = {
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
    const canonicalTags = corpus.locales.map((entry) => {
      assert.ok(Intl.getCanonicalLocales(entry.canonical_tag).length === 1);
      return entry.canonical_tag.toLowerCase();
    });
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


test("preserves distinct IANA language subtags instead of collapsing them into macrolanguages", () => {
  const tags = new Set(catalogue.languages.map((entry) => entry.tag.toLowerCase()));

  for (const tag of ["bxk", "gya", "kmr", "mhr"]) {
    assert.ok(tags.has(tag), `Expected specific IANA language subtag ${tag}`);
  }

  const input = copyCatalogue();
  for (const tag of ["luy", "gba", "ku", "chm"]) {
    input.languages.push({
      tag,
      display_name: `Macrolanguage ${tag}`,
      entry_kind: "macrolanguage",
      recognition_status: "not-yet-tested",
      model_ids: [],
      evidence: []
    });
  }

  assert.deepEqual(validateCatalogue(input, schema), []);
});

test("keeps Tagalog tokenizer code tl separate from Filipino model code fil", () => {
  const whisper = catalogue.model_profiles.find((entry) =>
    entry.model_id === "openai-whisper-multilingual-family"
  );

  assert.ok(whisper.language_tags.includes("tl"));
  assert.ok(!whisper.language_tags.includes("fil"));
  assert.ok(catalogue.languages.some((entry) => entry.tag === "tl"));
  assert.ok(catalogue.languages.some((entry) => entry.tag === "fil"));
});

test("links every research corpus locale to its matching language registry entry", () => {
  for (const corpus of corpusInventory.corpora) {
    for (const locale of corpus.locales) {
      const entry = catalogue.languages.find((language) =>
        language.tag.toLowerCase() === locale.canonical_tag.toLowerCase()
      );

      assert.ok(entry, `Missing language registry entry for ${locale.tag}`);
      assert.ok(
        entry.corpus_ids.includes(corpus.corpus_id),
        `Missing corpus reference ${corpus.corpus_id} for ${locale.tag}`
      );
    }
  }
});

test("uses explicit BCP 47 canonical tags rather than locale-library alias collapsing", () => {
  const aliases = corpusInventory.corpora.flatMap((corpus) =>
    corpus.locales.filter((entry) => entry.tag === "ipk" || entry.tag === "bxk" ||
      entry.tag === "gya" || entry.tag === "kmr" || entry.tag === "mhr")
  );
  const canonicalBySource = new Map(aliases.map((entry) => [entry.tag, entry.canonical_tag]));

  assert.equal(canonicalBySource.get("bxk"), "bxk");
  assert.equal(canonicalBySource.get("gya"), "gya");
  assert.equal(canonicalBySource.get("kmr"), "kmr");
  assert.equal(canonicalBySource.get("mhr"), "mhr");
  assert.equal(canonicalBySource.get("ipk"), "ik");
});


test("uses sourced IANA names for resolved Common Voice locale tags without claiming recognition support", () => {
  const ianaNames = {
  "abb": "Bankon",
  "abq": "Abaza",
  "ajg": "Aja (Benin)",
  "bag": "Tuki",
  "bba": "Baatonum",
  "bbl": "Bats",
  "bce": "Bamenyam",
  "bci": "Baoulé",
  "beb": "Bebele",
  "bft": "Balti",
  "bgp": "Eastern Balochi",
  "aat": "Arvanitika Albanian",
  "bkh": "Bakoko",
  "blk": "Pa'o Karen",
  "bnm": "Batanga",
  "bnn": "Bunun",
  "bri": "Mokpwe",
  "bsh": "Kati",
  "bsk": "Burushaski",
  "btv": "Bateri",
  "bsy": "Sabah Bisaya",
  "cdo": "Min Dong Chinese",
  "hux": "Nüpode Huitoto",
  "jqr": "Jaqaru",
  "kdh": "Tem",
  "kjh": "Khakas",
  "kls": "Kalasha",
  "kvx": "Parkari Koli",
  "kxp": "Wadiyara Koli",
  "prq": "Ashéninka Perené",
  "pua": "Western Highland Purepecha",
  "pwn": "Paiwan",
  "qup": "Southern Pastaza Quechua",
  "qur": "Yanahuanca Pasco Quechua",
  "qus": "Santiago del Estero Quichua",
  "qux": "Yauyos Quechua",
  "quy": "Ayacucho Quechua",
  "xka": "Kalkoti",
  "yaq": "Yaqui",
  "ydg": "Yidgha",
  "cjk": "Chokwe",
  "cnh": "Hakha Chin",
  "cpy": "South Ucayali Ashéninka",
  "cut": "Teutila Cuicatec",
  "cux": "Tepeuxila Cuicatec",
  "dag": "Dagbani",
  "dmk": "Domaaki",
  "dml": "Dameli",
  "dru": "Rukai",
  "ebr": "Ebrié",
  "lke": "Kenyi",
  "lth": "Thur",
  "meh": "Southwestern Tlaxiaco Mixtec",
  "mel": "Central Melanau",
  "mmc": "Michoacán Mazahua",
  "mnw": "Mon",
  "msi": "Sabah Malay",
  "pne": "Western Penan",
  "rwm": "Amba (Uganda)",
  "sdo": "Bukar-Sadung Bidayuh",
  "snv": "Sa'ban",
  "top": "Papantla Totonac",
  "ttj": "Tooro",
  "tuq": "Tedaga",
  "xkl": "Mainstream Kenyah",
  "var": "Huarijio",
  "wbl": "Wakhi",
  "wes": "Cameroon Pidgin",
  "xhe": "Khetrani",
  "zoc": "Copainalá Zoque",
  "bxk": "Bukusu",
  "gya": "Northwest Gbaya",
  "ik": "Inupiaq",
  "kmr": "Northern Kurdish",
  "mhr": "Eastern Mari",
  "eko": "Koti",
  "eto": "Eton (Cameroon)",
  "fmp": "Fe'fe'",
  "fub": "Adamawa Fulfulde",
  "fue": "Borgu Fulfulde",
  "gej": "Gen",
  "ggg": "Gurgula",
  "gid": "Gidar",
  "gig": "Goaria",
  "giz": "South Giziga",
  "gjk": "Kachi Koli",
  "gju": "Gujari",
  "gwc": "Gawri",
  "gwt": "Gawar-Bati",
  "haz": "Hazaragi",
  "hem": "Hemba",
  "hno": "Northern Hindko",
  "lrk": "Loarki",
  "lss": "Lasi",
  "mau": "Huautla Mazatec",
  "mbo": "Mbo (Cameroon)",
  "mcf": "Matsés",
  "mcn": "Masana",
  "mcx": "Mpiemo",
  "mdd": "Mbum",
  "mgg": "Mpumpong",
  "mhk": "Mungaka",
  "mki": "Dhatki",
  "mse": "Musey",
  "mug": "Musgu",
  "mve": "Marwari (Pakistan)",
  "mvy": "Indus Kohistani",
  "mxu": "Mada (Cameroon)",
  "ncx": "Central Puebla Nahuatl",
  "nhi": "Zacatlán-Ahuacatlán-Tepetzintla Nahuatl",
  "nla": "Ngombale",
  "nlv": "Orizaba Nahuatl",
  "nmz": "Nawdm",
  "nyu": "Nyungwe",
  "odk": "Od",
  "oru": "Ormuri",
  "phl": "Phalura",
  "phr": "Pahari-Potwari",
  "plk": "Kohistani Shina",
  "qva": "Ambo-Pasco Quechua",
  "qvi": "Imbabura Highland Quichua",
  "qvj": "Loja Highland Quichua",
  "qvl": "Cajatambo North Lima Quechua",
  "qwa": "Corongo Ancash Quechua",
  "qws": "Sihuas Ancash Quechua",
  "qxa": "Chiquián Ancash Quechua",
  "qxp": "Puno Quechua",
  "qxt": "Santa Ana de Tusi Pasco Quechua",
  "qxu": "Arequipa-La Unión Quechua",
  "qxw": "Jauja Wanca Quechua",
  "sbn": "Sindhi Bhil",
  "scl": "Shina",
  "skr": "Saraiki",
  "ssi": "Sansi",
  "sva": "Svan",
  "szy": "Sakizaya",
  "tar": "Central Tarahumara",
  "tay": "Atayal",
  "tui": "Tupuri",
  "tvu": "Tunen",
  "udl": "Wuzlam",
  "ush": "Ushojo",
  "cpx": "Pu-Xian Chinese",
  "hac": "Gurani",
  "hch": "Huichol",
  "kcn": "Nubi",
  "koo": "Konzo",
  "kzi": "Kelabit",
  "laj": "Lango (Uganda)",
  "led": "Lendu",
  "rki": "Rakhine",
  "ruc": "Ruuli",
  "tob": "Toba",
  "ukv": "Kuku"
};
  const ianaRegistry = "https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry";

  for (const [tag, displayName] of Object.entries(ianaNames)) {
    const language = catalogue.languages.find((entry) => entry.tag.toLowerCase() === tag);
    assert.ok(language, `Missing language entry for ${tag}`);
    assert.equal(language.display_name, displayName);
    assert.ok(language.evidence.includes(ianaRegistry));
    assert.notEqual(language.recognition_status, "verified", "a registry display name must never imply verified recognition support");

    const matchingLocales = corpusInventory.corpora.flatMap((corpus) =>
      corpus.locales.filter((locale) => locale.canonical_tag.toLowerCase() === tag)
    );
    assert.ok(matchingLocales.length > 0, `Missing corpus locale for ${tag}`);
    for (const locale of matchingLocales) {
      assert.equal(locale.display_name, displayName);
      assert.equal(
        locale.display_name_source,
        "IANA Language Subtag Registry (File-Date 2026-06-14)"
      );
    }
  }
});

test("every Common Voice locale has a sourced display name linked to the language catalogue", () => {
  const registryUrl = "https://www.iana.org/assignments/language-subtag-registry/language-subtag-registry";
  const ianaSource = "IANA Language Subtag Registry (File-Date 2026-06-14)";
  const cldrSource = "Unicode CLDR 49 en";
  const allLocales = corpusInventory.corpora.flatMap((corpus) => corpus.locales);
  const uniqueTags = new Set();

  for (const locale of allLocales) {
    const tag = locale.canonical_tag.toLowerCase();
    uniqueTags.add(tag);

    assert.equal(
      typeof locale.display_name,
      "string",
      `Missing sourced display name for ${tag}`
    );
    assert.ok(locale.display_name.trim().length > 0, `Empty display name for ${tag}`);

    const language = catalogue.languages.find((entry) =>
      entry.tag.toLowerCase() === tag
    );
    assert.ok(language, `Missing language catalogue entry for ${tag}`);
    assert.equal(
      language.display_name,
      locale.display_name,
      `Language/corpus display-name mismatch for ${tag}`
    );

    if (locale.display_name_source === ianaSource) {
      assert.ok(language.evidence.includes(registryUrl), `Missing IANA source evidence for ${tag}`);
    } else {
      assert.equal(
        locale.display_name_source,
        cldrSource,
        `Unexpected display-name source for ${tag}`
      );
    }
  }

  assert.equal(uniqueTags.size, 340);
});
