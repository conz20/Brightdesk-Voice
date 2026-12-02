#!/usr/bin/env node
/**
 * Refresh the supplementary Omnilingual ASR language/script claims inventory.
 * Developer-only maintenance; never run during customer installation/runtime.
 * Explicit flag required: --refresh-omnilingual-asr-0.2.0
 */
import { createHash } from "node:crypto";
import { readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const UPSTREAM_COMMIT = "145a12a668aace6c1d0d290128c1225571fc1955";
export const UPSTREAM_BLOB_SHA1 = "6a3d08684e543c5eab52a12f144d8c2234b10807";
export const UPSTREAM_PATH =
  "src/omnilingual_asr/models/wav2vec2_llama/lang_ids.py";
export const UPSTREAM_URL =
  `https://raw.githubusercontent.com/facebookresearch/omnilingual-asr/${UPSTREAM_COMMIT}/${UPSTREAM_PATH}`;

const CONFIRMATION = "--refresh-omnilingual-asr-0.2.0";

if (process.argv[1] &&
    import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  if (process.argv.length !== 3 || process.argv[2] !== CONFIRMATION) {
    console.error(`Refusing source download. Expected ${CONFIRMATION}`);
    process.exitCode = 2;
  } else {
    await main();
  }
}

/** Calculate the SHA-1 Git assigns to a blob containing these exact bytes. */
export function gitBlobSha1(bytes) {
  const body = Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes);
  const header = Buffer.from(`blob ${body.length}\0`);
  return createHash("sha1").update(header).update(body).digest("hex");
}

/** Extract language-script identifiers, preserving source-specific variant suffixes. */
export function extractLanguageScriptIds(sourceText) {
  if (typeof sourceText !== "string" || sourceText.length === 0) {
    throw new Error("upstream language list is empty");
  }

  const ids = [...sourceText.matchAll(/^\s*"([a-z]{3}_[A-Z][a-z]{3})",?\s*$/gm)]
    .map((match) => match[1]);

  if (ids.length === 0) {
    throw new Error("no valid language/script identifiers were found");
  }
  if (new Set(ids).size !== ids.length) {
    throw new Error("upstream language list contains a duplicate identifier");
  }
  return ids;
}

/**
 * Build a research-only catalogue from pinned upstream source bytes and the
 * repository's existing Glottolog discovery projection.
 *
 * This intentionally does not infer BCP 47 tags, expose ISO tables, or claim
 * that upstream model identifiers have been evaluated by Brightdesk.
 */
export function buildOmnilingualClaimsCatalogue({
  sourceBytes,
  glottologInventory,
  expectedSourceBlobSha1 = UPSTREAM_BLOB_SHA1,
  expectedEntryCount = 1672
}) {
  const bytes = Buffer.isBuffer(sourceBytes)
    ? sourceBytes
    : Buffer.from(sourceBytes ?? "");
  const actualBlobSha1 = gitBlobSha1(bytes);
  if (actualBlobSha1 !== expectedSourceBlobSha1) {
    throw new Error(
      `Git blob SHA-1 mismatch: expected ${expectedSourceBlobSha1}, received ${actualBlobSha1}`
    );
  }

  const sourceText = bytes.toString("utf8");
  const ids = extractLanguageScriptIds(sourceText);
  if (ids.length !== expectedEntryCount) {
    throw new Error(
      `unexpected upstream language/script entry count: expected ${expectedEntryCount}, received ${ids.length}`
    );
  }

  if (!glottologInventory || !Array.isArray(glottologInventory.languages)) {
    throw new Error("Glottolog discovery inventory is missing its languages array");
  }

  const byIsoCode = new Map();
  for (const language of glottologInventory.languages) {
    if (language?.modality !== "spoken" || !language.iso639_3) continue;
    if (byIsoCode.has(language.iso639_3)) {
      throw new Error(
        `ambiguous Glottolog ISO 639-3 discovery match: ${language.iso639_3}`
      );
    }
    byIsoCode.set(language.iso639_3, language);
  }

  const entries = ids.map((id) => {
    const [languageCode, scriptCode, ...variantParts] = id.split("_");
    const sourceVariantSuffix = variantParts.length > 0 ? variantParts.join("_") : null;
    const match = byIsoCode.get(languageCode);
    return {
      model_language_id: id,
      upstream_language_code: languageCode,
      script_code: scriptCode,
      source_variant_suffix: sourceVariantSuffix,
      glottolog_glottocode: match?.glottocode ?? null,
      glottolog_name: match?.name ?? null,
      name_source: match
        ? "Glottolog 5.4"
        : "Not matched in current Glottolog spoken-language projection",
      name_review_status: match
        ? "source-name-needs-community-review"
        : "unmatched",
      bcp47_tag: null,
      brightdesk_recognition_status: "upstream-claimed-not-evaluated"
    };
  });

  const languageCodes = new Set(entries.map((entry) => entry.upstream_language_code));
  const scriptCodes = new Set(entries.map((entry) => entry.script_code));
  const glottologNameMatches = entries.filter((entry) =>
    entry.glottolog_name !== null
  ).length;

  return {
    schema_version: "1.0.0",
    catalogue_id: "omnilingual-asr-language-script-claims",
    description:
      "Supplementary research inventory of upstream Omnilingual ASR language/script identifiers. Entries are model claims, not BCP 47 tags or verified Brightdesk dictation support.",
    source: {
      repository: "facebookresearch/omnilingual-asr",
      release: "0.2.0",
      commit: UPSTREAM_COMMIT,
      path: UPSTREAM_PATH,
      model_family: "wav2vec2_llama",
      git_blob_sha1: actualBlobSha1,
      source_language_list_url:
        `https://github.com/facebookresearch/omnilingual-asr/blob/${UPSTREAM_COMMIT}/${UPSTREAM_PATH}`,
      licence_evidence_url:
        `https://github.com/facebookresearch/omnilingual-asr/blob/${UPSTREAM_COMMIT}/LICENSE`,
      licence_summary:
        "Upstream README and repository LICENSE state Apache-2.0; the source file header separately refers to a BSD-style licence. Reconcile this notice before any model/code redistribution.",
      licence_review_status: "requires-reconciliation"
    },
    counts: {
      language_script_entries: entries.length,
      distinct_language_codes: languageCodes.size,
      distinct_script_codes: scriptCodes.size,
      identifiers_with_variant_suffix: entries.filter((entry) => entry.source_variant_suffix !== null).length,
      glottolog_name_matches: glottologNameMatches,
      unmatched_glottolog_names: entries.length - glottologNameMatches
    },
    limitations: [
      "Upstream language/script identifiers are kept separate from the canonical BCP 47 registry. bcp47_tag is intentionally null until each identifier is mapped using authoritative registry data.",
      "A model language/script identifier is an upstream claim only. It is not proof of Brightdesk accuracy, acceptable latency, offline support, or Windows/macOS/Linux compatibility.",
      "A language may appear with more than one script. The language/script entry count is not a count of distinct languages.",
      "Glottolog 5.4 names and Glottocodes are discovery metadata only. They require community-name review before customer-facing use.",
      "This file is a selected model-claim inventory, not a complete ISO 639-3/SIL code table and must not be exposed as a general language-code export.",
      "Sign languages are not included in microphone speech recognition. Keep them on a separate visual-language track.",
      "The upstream source licence notice requires reconciliation before Brightdesk redistributes model code or weights."
    ],
    entries
  };
}

async function main() {
  const response = await fetch(UPSTREAM_URL, { redirect: "follow" });
  if (!response.ok) {
    throw new Error(`upstream language list: HTTP ${response.status}`);
  }
  if (new URL(response.url).hostname !== "raw.githubusercontent.com") {
    throw new Error("unexpected upstream source host");
  }

  const sourceBytes = Buffer.from(await response.arrayBuffer());
  const glottologPath = resolve(
    dirname(fileURLToPath(import.meta.url)),
    "../data/global-language-inventory.json"
  );
  const glottologInventory = JSON.parse(readFileSync(glottologPath, "utf8"));

  const catalogue = buildOmnilingualClaimsCatalogue({
    sourceBytes,
    glottologInventory
  });
  const target = resolve(
    dirname(fileURLToPath(import.meta.url)),
    "../data/omnilingual-asr-language-claims.json"
  );
  const temporary = `${target}.tmp`;

  try {
    writeFileSync(temporary, `${JSON.stringify(catalogue, null, 2)}\n`, {
      encoding: "utf8",
      flag: "wx"
    });
    renameSync(temporary, target);
  } catch (error) {
    try { rmSync(temporary, { force: true }); } catch {}
    throw error;
  }

  const counts = catalogue.counts;
  console.log(
    `Wrote ${counts.language_script_entries} language/script claims across ${counts.distinct_language_codes} language codes and ${counts.distinct_script_codes} scripts; ${counts.glottolog_name_matches} Glottolog matches and ${counts.unmatched_glottolog_names} unmatched names.`
  );
}

