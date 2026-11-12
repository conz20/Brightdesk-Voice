#!/usr/bin/env node
/**
 * Refresh the Glottolog discovery snapshot.
 * Developer-only maintenance; never run at customer install or runtime.
 * Explicit flag required: --refresh-glottolog-v5.4
 */
import { createHash } from "node:crypto";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const CONFIRMATION = "--refresh-glottolog-v5.4";
if (process.argv[2] !== CONFIRMATION || process.argv.length !== 3) {
  console.error("Refusing source download. Expected " + CONFIRMATION);
  process.exitCode = 2;
} else {
  await main();
}

async function main() {
  const sources = [
    {
      path: "cldf/languages.csv",
      url: "https://raw.githubusercontent.com/glottolog/glottolog-cldf/v5.4/cldf/languages.csv",
      sha1: "ae726f85d573b462c0ab95d9c83c63f3e8faa17a",
    },
    {
      path: "cldf/values.csv",
      url: "https://raw.githubusercontent.com/glottolog/glottolog-cldf/v5.4/cldf/values.csv",
      sha1: "ac9258f5371765310f44bcb883f99bbf3cfe3508",
    },
  ];

  const sourceText = new Map();
  for (const source of sources) {
    const response = await fetch(source.url, { redirect: "follow" });
    if (!response.ok) throw new Error(source.path + ": HTTP " + response.status);
    if (new URL(response.url).hostname !== "raw.githubusercontent.com") {
      throw new Error("Unexpected source host for " + source.path);
    }

    const bytes = Buffer.from(await response.arrayBuffer());
    const header = Buffer.from("blob " + bytes.length + "\0");
    const actualSha1 = createHash("sha1")
      .update(header)
      .update(bytes)
      .digest("hex");
    if (actualSha1 !== source.sha1) {
      throw new Error("Pinned Git blob SHA-1 mismatch for " + source.path);
    }
    sourceText.set(source.path, bytes.toString("utf8"));
  }

  const languoids = parseCsv(sourceText.get("cldf/languages.csv"));
  const values = parseCsv(sourceText.get("cldf/values.csv"));
  if (languoids.length !== 27275 || values.length !== 181251) {
    throw new Error("Unexpected Glottolog 5.4 source row totals");
  }

  const categoryById = new Map(
    values
      .filter((row) => row.Parameter_ID === "category")
      .map((row) => [row.Language_ID, row.Value]),
  );
  const ids = new Set();
  const levels = {};
  const categories = {};
  const records = [];

  for (const row of languoids) {
    if (!row.ID || ids.has(row.ID)) {
      throw new Error("Missing or duplicate Glottocode: " + row.ID);
    }
    ids.add(row.ID);

    const category = categoryById.get(row.ID);
    if (!category) throw new Error("Missing category for " + row.ID);
    if (!row.Name || !["family", "language", "dialect"].includes(row.Level)) {
      throw new Error("Invalid languoid record: " + row.ID);
    }

    const record = {
      glottocode: row.ID,
      name: row.Name,
      level: row.Level,
      category,
    };
    levels[record.level] = (levels[record.level] || 0) + 1;
    categories[category] = (categories[category] || 0) + 1;

    if (row.Macroarea) record.macroareas = row.Macroarea.split(";").filter(Boolean);
    if (row.Countries) record.countries = row.Countries.split(";").filter(Boolean);
    if (row.Family_ID) record.family_glottocode = row.Family_ID;
    if (row.Language_ID) record.parent_language_glottocode = row.Language_ID;
    if (row.First_Year_Of_Documentation) {
      record.first_year_documented = Number(row.First_Year_Of_Documentation);
    }
    if (row.Last_Year_Of_Documentation) {
      record.last_year_documented = Number(row.Last_Year_Of_Documentation);
    }
    if (row.Is_Isolate === "true" || row.Is_Isolate === "false") {
      record.is_isolate = row.Is_Isolate === "true";
    }
    records.push(record);
  }

  if (categoryById.size !== records.length) {
    throw new Error("Category assignments do not match the languoid inventory");
  }

  const expectedLevels = { dialect: 13773, family: 4879, language: 8623 };
  const expectedCategories = {
    Artificial_Language: 31,
    Bookkeeping: 380,
    Dialect: 13773,
    Family: 4673,
    Mixed_Language: 4,
    Pidgin: 87,
    Pseudo_Family: 206,
    Sign_Language: 228,
    Speech_Register: 20,
    Spoken_L1_Language: 7685,
    Unattested: 64,
    Unclassifiable: 124,
  };
  if (JSON.stringify(sortObject(levels)) !== JSON.stringify(expectedLevels)) {
    throw new Error("Glottolog level totals changed");
  }
  if (JSON.stringify(sortObject(categories)) !== JSON.stringify(expectedCategories)) {
    throw new Error("Glottolog category totals changed");
  }

  records.sort((a, b) => a.glottocode.localeCompare(b.glottocode));
  for (const record of records) {
    if (record.family_glottocode && !ids.has(record.family_glottocode)) {
      throw new Error("Unknown family reference: " + record.family_glottocode);
    }
    if (record.parent_language_glottocode && !ids.has(record.parent_language_glottocode)) {
      throw new Error("Unknown parent-language reference: " + record.parent_language_glottocode);
    }
  }

  const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
  const dataDirectory = resolve(root, "data/glottolog-languoid-inventory");
  await rm(dataDirectory, { recursive: true, force: true });
  await mkdir(dataDirectory, { recursive: true });

  const recordFiles = [];
  for (let start = 0; start < records.length; start += 2000) {
    const subset = records.slice(start, start + 2000);
    const fileName = "records-" + String(recordFiles.length + 1).padStart(3, "0") + ".json";
    await writeFile(resolve(dataDirectory, fileName), JSON.stringify(subset) + "\n", "utf8");
    recordFiles.push({
      path: "data/glottolog-languoid-inventory/" + fileName,
      record_count: subset.length,
    });
  }

  const manifest = {
    schema_version: 1,
    source: {
      dataset: "Glottolog 5.4",
      version: "5.4",
      release_date: "2026-11-10",
      citation: "Hammarström, Harald & Forkel, Robert & Haspelmath, Martin & Bank, Sebastian. 2026. Glottolog 5.4. Leipzig: Max Planck Institute for Evolutionary Anthropology.",
      license: "CC BY 4.0",
      license_url: "https://creativecommons.org/licenses/by/4.0/",
      dataset_url: "https://github.com/glottolog/glottolog-cldf/tree/v5.4/cldf",
      release_url: "https://github.com/glottolog/glottolog-cldf/releases/tag/v5.4",
      source_files: sources.map((source) => ({
        path: source.path,
        git_blob_sha1: source.sha1,
      })),
      transformation: "Joined Glottolog Level and Category by Glottocode. Retained names, Glottocodes, record categories, family/language relationships, macroareas, country codes and documentation dates. Deliberately omitted ISO 639-3 code columns, coordinates and raw bibliography rows. This is a discovery index, not a speech-recognition support list or BCP 47 registry.",
    },
    counts: {
      record_count: records.length,
      level_counts: sortObject(levels),
      category_counts: sortObject(categories),
      spoken_l1_language_count: categories.Spoken_L1_Language,
      sign_language_count: categories.Sign_Language,
      dialect_count: levels.dialect,
    },
    record_files: recordFiles,
  };

  await writeFile(
    resolve(root, "data/glottolog-languoid-inventory.json"),
    JSON.stringify(manifest, null, 2) + "\n",
    "utf8",
  );
  console.log("Wrote " + records.length + " Glottolog records across " + recordFiles.length + " shards.");
}

function parseCsv(source) {
  const rows = [];
  let row = [];
  let field = "";
  let quoted = false;

  for (let index = 0; index < source.length; index += 1) {
    const character = source[index];
    if (quoted) {
      if (character === '"' && source[index + 1] === '"') {
        field += '"';
        index += 1;
      } else if (character === '"') {
        quoted = false;
      } else {
        field += character;
      }
    } else if (character === '"') {
      quoted = true;
    } else if (character === ",") {
      row.push(field);
      field = "";
    } else if (character === "\n") {
      row.push(field.replace(/\r$/, ""));
      rows.push(row);
      row = [];
      field = "";
    } else {
      field += character;
    }
  }

  if (quoted) throw new Error("Unterminated CSV field");
  if (field.length > 0 || row.length > 0) {
    row.push(field.replace(/\r$/, ""));
    rows.push(row);
  }

  const headers = rows.shift();
  if (!headers) throw new Error("Missing CSV header");
  return rows
    .filter((fields) => fields.some((value) => value !== ""))
    .map((fields) =>
      Object.fromEntries(headers.map((header, index) => [header, fields[index] ?? ""])),
    );
}

function sortObject(value) {
  return Object.fromEntries(
    Object.entries(value).sort(([left], [right]) => left.localeCompare(right)),
  );
}
