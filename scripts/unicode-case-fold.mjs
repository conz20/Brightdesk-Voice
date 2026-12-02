import { readFileSync } from "node:fs";

/** Pinned Unicode default full case-fold data version. */
export const UNICODE_CASE_FOLD_VERSION = "15.1.0";

const mappingText = readFileSync(
  new URL("./data/case-folding-15.1.0.txt", import.meta.url),
  "utf8"
);

const CASE_FOLD = new Map();
for (const rawLine of mappingText.split(/\r?\n/u)) {
  const line = rawLine.trim();
  if (line.length === 0 || line.startsWith("#")) continue;

  const [source, target] = line.split(";");
  if (!source || !target) {
    throw new Error("Invalid pinned Unicode case-fold data row");
  }

  const targets = target.trim().split(/\s+/u).map((value) => Number.parseInt(value, 16));
  if (
    targets.length === 0 ||
    targets.some((value) => !Number.isInteger(value) || value < 0 || value > 0x10ffff)
  ) {
    throw new Error("Invalid pinned Unicode case-fold mapping");
  }

  const range = source.trim().split("-").map((value) => Number.parseInt(value, 16));
  if (range.length === 2) {
    if (targets.length !== 1 || range[1] < range[0]) {
      throw new Error("Invalid compressed case-fold range");
    }
    for (let codePoint = range[0]; codePoint <= range[1]; codePoint += 1) {
      if (CASE_FOLD.has(codePoint)) throw new Error("Duplicate Unicode case-fold source");
      CASE_FOLD.set(codePoint, String.fromCodePoint(targets[0] + codePoint - range[0]));
    }
  } else if (range.length === 1) {
    if (CASE_FOLD.has(range[0])) throw new Error("Duplicate Unicode case-fold source");
    CASE_FOLD.set(
      range[0],
      targets.map((value) => String.fromCodePoint(value)).join("")
    );
  } else {
    throw new Error("Invalid Unicode case-fold source code point");
  }
}

/**
 * Applies Unicode 15.1.0 default full case folding for internal comparisons.
 * The result is not display text; callers must retain the original spelling.
 */
export function unicodeDefaultCaseFold(value) {
  if (typeof value !== "string") throw new TypeError("Case-fold input must be a string");

  let folded = "";
  for (const character of value.normalize("NFC")) {
    folded += CASE_FOLD.get(character.codePointAt(0)) ?? character;
  }
  return folded.normalize("NFC");
}
