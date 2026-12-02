import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";
import { validateDocumentAgainstSchema } from "./validate-language-coverage.mjs";

const PINNED_SOURCE_COMMIT = "145a12a668aace6c1d0d290128c1225571fc1955";
const PINNED_SOURCE_BLOB = "6a3d08684e543c5eab52a12f144d8c2234b10807";

function validateSemantics(catalogue, errors) {
  const source = catalogue?.source;
  const counts = catalogue?.counts;
  const entries = Array.isArray(catalogue?.entries) ? catalogue.entries : [];

  if (source && typeof source === "object") {
    if (source.model_family !== "wav2vec2_llama") {
      errors.push("source.model_family: must remain tied to the exact upstream model family");
    }
    if (source.commit !== PINNED_SOURCE_COMMIT) {
      errors.push("source.commit: must remain pinned to the reviewed upstream revision");
    }
    if (source.git_blob_sha1 !== PINNED_SOURCE_BLOB) {
      errors.push("source.git_blob_sha1: does not match the reviewed upstream language list");
    }
    if (typeof source.source_language_list_url === "string" &&
        !source.source_language_list_url.includes(PINNED_SOURCE_COMMIT)) {
      errors.push("source.source_language_list_url: must address the pinned commit");
    }
    if (typeof source.licence_summary !== "string" ||
        !source.licence_summary.includes("Apache-2.0") ||
        !source.licence_summary.includes("BSD-style") ||
        !/reconcil/i.test(source.licence_summary)) {
      errors.push("source.licence_summary: must preserve the open Apache-2.0/BSD-style notice discrepancy");
    }
    if (source.licence_review_status !== "requires-reconciliation") {
      errors.push("source.licence_review_status: must remain requires-reconciliation until reviewed");
    }
  }

  const seenIds = new Set();
  const languageCodes = new Set();
  const scriptCodes = new Set();
  let nameMatches = 0;
  let unmatchedNames = 0;
  let variantSuffixes = 0;

  entries.forEach((entry, index) => {
    if (!entry || typeof entry !== "object" || Array.isArray(entry)) return;

    const id = entry.model_language_id;
    if (typeof id === "string") {
      if (seenIds.has(id)) {
        errors.push(`entries[${index}]: duplicate model_language_id ${id}`);
      } else {
        seenIds.add(id);
      }
    }

    if (typeof entry.upstream_language_code === "string") {
      languageCodes.add(entry.upstream_language_code);
    }
    if (typeof entry.script_code === "string") {
      scriptCodes.add(entry.script_code);
    }

    if (typeof entry.upstream_language_code === "string" &&
        typeof entry.script_code === "string" && typeof id === "string") {
      const idParts = id.split("_");
      const suffix = idParts.slice(2).join("_") || null;
      if (idParts.length < 2 || idParts[0] !== entry.upstream_language_code ||
          idParts[1] !== entry.script_code || suffix !== entry.source_variant_suffix) {
        errors.push(`entries[${index}]: model_language_id does not match its language, script and variant fields`);
      }
      if (suffix !== null) variantSuffixes += 1;
    }

    if (entry.bcp47_tag !== null) {
      errors.push(`entries[${index}]: bcp47_tag must remain null until authoritative mapping is reviewed`);
    }

    if (entry.brightdesk_recognition_status !== "upstream-claimed-not-evaluated") {
      errors.push(`entries[${index}]: brightdesk_recognition_status must remain upstream-claimed-not-evaluated`);
    }

    const hasGlottologName = typeof entry.glottolog_name === "string" &&
      entry.glottolog_name.trim().length > 0;
    const hasGlottologCode = typeof entry.glottolog_glottocode === "string" &&
      entry.glottolog_glottocode.trim().length > 0;

    if (hasGlottologName !== hasGlottologCode) {
      errors.push(`entries[${index}]: Glottolog name and Glottocode must both be present or both be null`);
    }

    if (hasGlottologName && hasGlottologCode) {
      nameMatches += 1;
      if (entry.name_source !== "Glottolog 5.4" ||
          entry.name_review_status !== "source-name-needs-community-review") {
        errors.push(`entries[${index}]: matched names must retain Glottolog provenance and community review status`);
      }
    } else {
      unmatchedNames += 1;
      if (entry.name_source !== "Not matched in current Glottolog spoken-language projection" ||
          entry.name_review_status !== "unmatched") {
        errors.push(`entries[${index}]: unmatched names must remain explicitly marked unmatched`);
      }
    }
  });

  if (counts && typeof counts === "object") {
    const expected = {
      language_script_entries: entries.length,
      distinct_language_codes: languageCodes.size,
      distinct_script_codes: scriptCodes.size,
      identifiers_with_variant_suffix: variantSuffixes,
      glottolog_name_matches: nameMatches,
      unmatched_glottolog_names: unmatchedNames
    };
    for (const [field, actual] of Object.entries(expected)) {
      if (counts[field] !== actual) {
        errors.push(`counts.${field}: expected ${actual} from entries, received ${counts[field]}`);
      }
    }
  }

  const limitations = Array.isArray(catalogue?.limitations) ? catalogue.limitations.join("\n") : "";
  for (const phrase of ["BCP 47", "not proof", "Sign languages"]) {
    if (!limitations.includes(phrase)) {
      errors.push(`limitations: required statement is missing: ${phrase}`);
    }
  }
}

/**
 * Validates the pinned upstream language/script claims without promoting them
 * to BCP 47 identities or Brightdesk recognition support.
 */
export function validateOmnilingualClaims(catalogue, schema) {
  const errors = validateDocumentAgainstSchema(catalogue, schema);
  if (catalogue && typeof catalogue === "object" && !Array.isArray(catalogue)) {
    validateSemantics(catalogue, errors);
  }
  return errors;
}

export function validateOmnilingualFiles(cataloguePath, schemaPath) {
  const catalogue = JSON.parse(readFileSync(cataloguePath, "utf8"));
  const schema = JSON.parse(readFileSync(schemaPath, "utf8"));
  return { catalogue, errors: validateOmnilingualClaims(catalogue, schema) };
}

function main() {
  const root = process.cwd();
  let result;
  try {
    result = validateOmnilingualFiles(
      resolve(root, "data/omnilingual-asr-language-claims.json"),
      resolve(root, "schemas/omnilingual-asr-language-claims.schema.json")
    );
  } catch (error) {
    console.error(`Unable to read or validate Omnilingual ASR language claims: ${error.message}`);
    process.exitCode = 1;
    return;
  }

  if (result.errors.length > 0) {
    console.error("Omnilingual ASR language-claim validation failed:");
    for (const error of result.errors) console.error(`- ${error}`);
    process.exitCode = 1;
    return;
  }

  const counts = result.catalogue.counts;
  console.log(
    `Validated ${counts.language_script_entries} upstream language/script claims across ${counts.distinct_language_codes} language codes and ${counts.distinct_script_codes} scripts; ${counts.glottolog_name_matches} names matched and ${counts.unmatched_glottolog_names} remain unmatched. No entry is classified as verified Brightdesk support.`
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main();
}
