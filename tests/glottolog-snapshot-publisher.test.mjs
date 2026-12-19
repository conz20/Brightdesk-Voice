import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import test from "node:test";
import { publishGlottologSnapshot } from "../scripts/publish-glottolog-snapshot.mjs";

async function makeFixture(t) {
  const root = await mkdtemp(join(tmpdir(), "brightdesk-glottolog-publish-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const dataDirectory = join(root, "data", "glottolog-languoid-inventory");
  const manifestPath = join(root, "data", "glottolog-languoid-inventory.json");
  await mkdir(dataDirectory, { recursive: true });
  return { root, dataDirectory, manifestPath };
}

test("publishes a complete staged snapshot and replaces old files", async (t) => {
  const fixture = await makeFixture(t);
  await writeFile(join(fixture.dataDirectory, "old.json"), "old snapshot");
  await writeFile(fixture.manifestPath, '{"version":"old"}\n');

  const records = [
    { glottocode: "abcd1234", name: "Example language", level: "language", category: "Spoken_L1_Language" },
    { glottocode: "efgh1234", name: "Example dialect", level: "dialect", category: "Dialect" },
    { glottocode: "ijkl1234", name: "Example family", level: "family", category: "Family" },
  ];
  const result = await publishGlottologSnapshot({
    ...fixture,
    records,
    manifest: { schema_version: 1, counts: { record_count: 3 } },
    recordsPerShard: 2,
  });

  assert.equal(result.recordCount, 3);
  assert.deepEqual(result.recordFiles.map(file => file.record_count), [2, 1]);
  assert.deepEqual((await readdir(fixture.dataDirectory)).sort(), ["records-001.json", "records-002.json"]);
  const first = JSON.parse(await readFile(join(fixture.dataDirectory, "records-001.json"), "utf8"));
  assert.deepEqual(first, records.slice(0, 2));
  const manifest = JSON.parse(await readFile(fixture.manifestPath, "utf8"));
  assert.equal(manifest.counts.record_count, 3);
  assert.deepEqual(manifest.record_files, result.recordFiles);
  assert.deepEqual((await readdir(join(fixture.root, "data"))).sort(), ["glottolog-languoid-inventory", "glottolog-languoid-inventory.json"]);
});

test("restores the previous complete snapshot if manifest replacement fails", async (t) => {
  const fixture = await makeFixture(t);
  const oldRecords = "previous complete snapshot";
  const oldManifest = '{"version":"previous"}\n';
  await writeFile(join(fixture.dataDirectory, "old.json"), oldRecords);
  await writeFile(fixture.manifestPath, oldManifest);

  const records = [
    { glottocode: "abcd1234", name: "Replacement", level: "language", category: "Spoken_L1_Language" },
  ];
  const renameWithFailure = async (from, to) => {
    if (from.includes(".glottolog-languoid-inventory-stage-") && basename(from) === "manifest.json") {
      throw new Error("simulated manifest replacement failure");
    }
    return rename(from, to);
  };

  await assert.rejects(
    publishGlottologSnapshot({
      ...fixture,
      records,
      manifest: { schema_version: 1 },
      renameFile: renameWithFailure,
    }),
    /simulated manifest replacement failure/,
  );

  assert.equal(await readFile(join(fixture.dataDirectory, "old.json"), "utf8"), oldRecords);
  assert.equal(await readFile(fixture.manifestPath, "utf8"), oldManifest);
  assert.deepEqual((await readdir(join(fixture.root, "data"))).sort(), ["glottolog-languoid-inventory", "glottolog-languoid-inventory.json"]);
});


test("retains recovery files if rollback cannot restore the previous manifest", async (t) => {
  const fixture = await makeFixture(t);
  const oldRecords = "previous complete snapshot";
  const oldManifest = '{"version":"previous"}\n';
  await writeFile(join(fixture.dataDirectory, "old.json"), oldRecords);
  await writeFile(fixture.manifestPath, oldManifest);

  const renameWithRollbackFailure = async (from, to) => {
    if (from.includes(".glottolog-languoid-inventory-stage-") && basename(from) === "manifest.json") {
      throw new Error("simulated new manifest replacement failure");
    }
    if (basename(from) === "previous-manifest.json" && to === fixture.manifestPath) {
      throw new Error("simulated previous manifest restoration failure");
    }
    return rename(from, to);
  };

  let failure;
  try {
    await publishGlottologSnapshot({
      ...fixture,
      records: [{ glottocode: "abcd1234", name: "Replacement", level: "language", category: "Spoken_L1_Language" }],
      manifest: { schema_version: 1 },
      renameFile: renameWithRollbackFailure,
    });
  } catch (error) {
    failure = error;
  }

  assert.ok(failure instanceof AggregateError);
  assert.match(failure.message, /rollback was incomplete/);
  const recoveryPath = failure.message.match(/retained at (.+)$/)?.[1];
  assert.ok(recoveryPath, "recovery directory must be reported");
  assert.equal(await readFile(join(fixture.dataDirectory, "old.json"), "utf8"), oldRecords);
  assert.equal(await readFile(join(recoveryPath, "previous-manifest.json"), "utf8"), oldManifest);
  assert.equal(await readdir(fixture.dataDirectory).then(files => files.includes("old.json")), true);
});
