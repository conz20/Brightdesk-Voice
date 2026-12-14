import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

const VALID_RECOGNITION_STATUSES = new Set([
  "not-yet-tested",
  "model-claims-coverage",
  "experimental",
  "usable-with-limitations",
  "verified",
  "not-yet-available"
]);

const VALID_DISTRIBUTION_DECISIONS = new Set([
  "prototype-baseline",
  "research-candidate",
  "blocked-pending-rights-review",
  "rejected"
]);

function matchesType(value, expected) {
  const types = Array.isArray(expected) ? expected : [expected];
  return types.some((type) => {
    switch (type) {
      case "object": return value !== null && typeof value === "object" && !Array.isArray(value);
      case "array": return Array.isArray(value);
      case "string": return typeof value === "string";
      case "boolean": return typeof value === "boolean";
      case "integer": return Number.isSafeInteger(value);
      case "number": return typeof value === "number" && Number.isFinite(value);
      case "null": return value === null;
      default: return false;
    }
  });
}

function isValidDate(value) {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const date = new Date(`${value}T00:00:00.000Z`);
  return Number.isFinite(date.getTime()) && date.toISOString().slice(0, 10) === value;
}

function isValidUri(value) {
  if (typeof value !== "string" || value.length === 0) return false;
  try {
    const parsed = new URL(value);
    return Boolean(parsed.protocol);
  } catch {
    return false;
  }
}

function validateSchemaValue(value, schema, path, errors) {
  if (Array.isArray(schema.anyOf)) {
    const branchErrors = schema.anyOf.map((branch) => {
      const localErrors = [];
      validateSchemaValue(value, branch, path, localErrors);
      return localErrors;
    });
    if (branchErrors.every((items) => items.length > 0)) {
      errors.push(`${path}: does not match any allowed schema branch`);
    }
    return;
  }

  if (schema.type && !matchesType(value, schema.type)) {
    errors.push(`${path}: expected type ${[].concat(schema.type).join(" or ")}`);
    return;
  }

  if (Object.hasOwn(schema, "const") && value !== schema.const) {
    errors.push(`${path}: must equal ${JSON.stringify(schema.const)}`);
  }

  if (Array.isArray(schema.enum) && !schema.enum.includes(value)) {
    errors.push(`${path}: must be one of ${schema.enum.join(", ")}`);
  }

  if (typeof value === "string") {
    if (schema.minLength !== undefined && value.length < schema.minLength) {
      errors.push(`${path}: must contain at least ${schema.minLength} character(s)`);
    }
    if (schema.maxLength !== undefined && value.length > schema.maxLength) {
      errors.push(`${path}: must contain no more than ${schema.maxLength} character(s)`);
    }
    if (schema.pattern && !(new RegExp(schema.pattern).test(value))) {
      errors.push(`${path}: does not match the required pattern`);
    }
    if (schema.format === "date" && !isValidDate(value)) {
      errors.push(`${path}: must be a real calendar date in YYYY-MM-DD format`);
    }
    if (schema.format === "uri" && !isValidUri(value)) {
      errors.push(`${path}: must be an absolute URI`);
    }
  }

  if (typeof value === "number") {
    if (schema.minimum !== undefined && value < schema.minimum) {
      errors.push(`${path}: must be greater than or equal to ${schema.minimum}`);
    }
    if (schema.maximum !== undefined && value > schema.maximum) {
      errors.push(`${path}: must be less than or equal to ${schema.maximum}`);
    }
  }

  if (Array.isArray(value)) {
    if (schema.minItems !== undefined && value.length < schema.minItems) {
      errors.push(`${path}: must contain at least ${schema.minItems} item(s)`);
    }
    if (schema.maxItems !== undefined && value.length > schema.maxItems) {
      errors.push(`${path}: must contain no more than ${schema.maxItems} item(s)`);
    }
    if (schema.uniqueItems) {
      const serialised = value.map((item) => JSON.stringify(item));
      if (new Set(serialised).size !== serialised.length) {
        errors.push(`${path}: items must be unique`);
      }
    }
    if (schema.items) {
      value.forEach((item, index) => {
        validateSchemaValue(item, schema.items, `${path}[${index}]`, errors);
      });
    }
  }

  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    for (const key of schema.required ?? []) {
      if (!Object.hasOwn(value, key)) {
        errors.push(`${path}.${key}: required property is missing`);
      }
    }

    const properties = schema.properties ?? {};
    for (const [key, childSchema] of Object.entries(properties)) {
      if (Object.hasOwn(value, key)) {
        validateSchemaValue(value[key], childSchema, `${path}.${key}`, errors);
      }
    }

    for (const key of Object.keys(value)) {
      if (Object.hasOwn(properties, key)) continue;
      if (schema.additionalProperties === false) {
        errors.push(`${path}.${key}: additional property is not allowed`);
      } else if (schema.additionalProperties && typeof schema.additionalProperties === "object") {
        validateSchemaValue(
          value[key],
          schema.additionalProperties,
          `${path}.${key}`,
          errors
        );
      }
    }
  }
}

function canonicalLanguageTag(tag) {
  if (typeof tag !== "string" || tag.length === 0) return null;
  try {
    // Validate syntax with Intl, but preserve the registered BCP 47 subtag.
    // Locale-library aliases can collapse a specific language into a wider
    // macrolanguage; IANA identity, not display-name aliasing, governs this
    // registry's identity and duplicate checks.
    Intl.getCanonicalLocales(tag);
    return tag.toLowerCase();
  } catch {
    return null;
  }
}

function isValidLanguageTag(tag) {
  return canonicalLanguageTag(tag) !== null;
}

function validateSemantics(catalogue, errors) {
  const modelProfiles = Array.isArray(catalogue.model_profiles) ? catalogue.model_profiles : [];
  const languages = Array.isArray(catalogue.languages) ? catalogue.languages : [];
  const modelsById = new Map();

  for (const model of modelProfiles) {
    if (model && typeof model.model_id === "string") {
      if (modelsById.has(model.model_id)) {
        errors.push(`duplicate model_id: ${model.model_id}`);
      } else {
        modelsById.set(model.model_id, model);
      }

      if (!VALID_DISTRIBUTION_DECISIONS.has(model.distribution_decision)) {
        errors.push(`model ${model.model_id}: invalid distribution decision`);
      }

      if (Array.isArray(model.language_tags)) {
        for (const tag of model.language_tags) {
          if (!isValidLanguageTag(tag)) {
            errors.push(`model ${model.model_id}: invalid BCP 47 language tag ${tag}`);
          }
        }
      }

      const explicitTagCount = model.language_token_count ?? model.claimed_language_count;
      const countField = model.language_token_count !== null &&
        model.language_token_count !== undefined
        ? "language_token_count"
        : "claimed_language_count";
      if (Array.isArray(model.language_tags) &&
          explicitTagCount !== null &&
          explicitTagCount !== undefined &&
          model.language_tags.length > 0 &&
          explicitTagCount !== model.language_tags.length) {
        errors.push(`model ${model.model_id}: ${countField} does not match the explicit language_tags list`);
      }

      if (Array.isArray(model.variant_names) &&
          model.claimed_variant_count !== null &&
          model.claimed_variant_count !== undefined &&
          model.variant_names.length > 0 &&
          model.claimed_variant_count !== model.variant_names.length) {
        errors.push(`model ${model.model_id}: claimed_variant_count does not match the variant_names list`);
      }

      const licenceText = typeof model.licence === "string" ? model.licence : "";
      const isNonCommercial = /(?:CC[- ]BY[- ]NC|non-commercial|noncommercial)/i.test(licenceText);
      const rightsRestricted = model.licence_evidence === "restricted" || isNonCommercial;
      if (rightsRestricted &&
          !["blocked-pending-rights-review", "rejected"].includes(model.distribution_decision)) {
        errors.push(`model ${model.model_id}: non-commercial licence or restricted rights must remain blocked or rejected`);
      }
    }
  }

  const seenTags = new Set();
  for (const language of languages) {
    if (!language || typeof language !== "object") continue;
    const tag = language.tag;

    if (!isValidLanguageTag(tag)) {
      errors.push(`language entry: invalid BCP 47 language tag ${String(tag)}`);
    } else {
      const canonicalTag = canonicalLanguageTag(tag);
      if (seenTags.has(canonicalTag)) {
        errors.push(`duplicate language tag: ${tag}`);
      } else {
        seenTags.add(canonicalTag);
      }
    }

    if (!VALID_RECOGNITION_STATUSES.has(language.recognition_status)) {
      errors.push(`language ${tag}: invalid recognition status`);
    }

    const linkedModels = [];
    for (const modelId of language.model_ids ?? []) {
      const model = modelsById.get(modelId);
      if (!model) {
        errors.push(`language ${tag}: unknown model reference ${modelId}`);
      } else {
        linkedModels.push(model);
      }
    }

    if (language.recognition_status === "model-claims-coverage") {
      const languageKey = canonicalLanguageTag(tag)?.toLowerCase();
      const matchingClaim = typeof languageKey === "string" && linkedModels.some((model) =>
        Array.isArray(model.language_tags) &&
        model.language_tags.some((modelTag) =>
          canonicalLanguageTag(modelTag)?.toLowerCase() === languageKey
        )
      );
      if (!matchingClaim) {
        errors.push(`language ${tag}: linked model does not claim language tag ${tag}`);
      }
    }

    if (language.recognition_status === "verified") {
      const proof = language.verification;
      const hasIndependentReview =
        proof &&
        Array.isArray(proof.human_reviewers) &&
        proof.human_reviewers.length >= 2 &&
        typeof proof.evaluation_corpus_id === "string" &&
        proof.evaluation_corpus_id.trim().length > 0 &&
        Array.isArray(proof.metrics) &&
        proof.metrics.length > 0 &&
        Array.isArray(proof.platform_results) &&
        proof.platform_results.length > 0 &&
        isValidDate(proof.reviewed_at) &&
        isValidDate(language.last_verified);

      const hasVerifiedModel = linkedModels.some((model) =>
        model.platform_verification === "verified" &&
        model.licence_evidence === "independently-reviewed" &&
        model.distribution_decision === "prototype-baseline"
      );

      if (!hasIndependentReview || !hasVerifiedModel) {
        errors.push(`language ${tag}: verified status requires independent speaker and platform evidence`);
      }
    }
  }
}

/**
 * Validate a language coverage catalogue against its JSON Schema and
 * Brightdesk-specific evidence rules. Returns an empty array when valid.
 */
export function validateDocumentAgainstSchema(document, schema) {
  const errors = [];
  validateSchemaValue(document, schema, "$", errors);
  return errors;
}

export function validateCatalogue(catalogue, schema) {
  const errors = validateDocumentAgainstSchema(catalogue, schema);

  if (catalogue && typeof catalogue === "object" && !Array.isArray(catalogue)) {
    validateSemantics(catalogue, errors);
  }

  return errors;
}

export function validateFiles(cataloguePath, schemaPath) {
  const catalogue = JSON.parse(readFileSync(cataloguePath, "utf8"));
  const schema = JSON.parse(readFileSync(schemaPath, "utf8"));
  return { catalogue, errors: validateCatalogue(catalogue, schema) };
}

function main() {
  const root = process.cwd();
  const cataloguePath = resolve(root, "data/language-coverage.json");
  const schemaPath = resolve(root, "schemas/language-coverage.schema.json");
  const globalInventoryPath = resolve(root, "data/global-language-inventory.json");
  const globalSchemaPath = resolve(root, "schemas/global-language-inventory.schema.json");

  let result;
  let globalInventory;
  let globalErrors;
  try {
    result = validateFiles(cataloguePath, schemaPath);
    globalInventory = JSON.parse(readFileSync(globalInventoryPath, "utf8"));
    const globalSchema = JSON.parse(readFileSync(globalSchemaPath, "utf8"));
    globalErrors = validateDocumentAgainstSchema(globalInventory, globalSchema);
  } catch (error) {
    console.error(`Unable to read or validate Brightdesk language data: ${error.message}`);
    process.exitCode = 1;
    return;
  }

  if (result.errors.length > 0) {
    console.error("Language coverage validation failed:");
    for (const error of result.errors) console.error(`- ${error}`);
    process.exitCode = 1;
  }

  if (globalErrors.length > 0) {
    console.error("Global language discovery inventory validation failed:");
    for (const error of globalErrors) console.error(`- ${error}`);
    process.exitCode = 1;
  }

  if (process.exitCode === 1) return;

  console.log(
    `Validated ${result.catalogue.languages.length} BCP 47 recognition entries, ${result.catalogue.model_profiles.length} model profiles, and ${globalInventory.languages.length} Glottolog discovery records.`
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main();
}
