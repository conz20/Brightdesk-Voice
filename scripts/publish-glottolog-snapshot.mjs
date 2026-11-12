import { access, mkdir, mkdtemp, rename, rm, writeFile } from "node:fs/promises";
import { basename, dirname, resolve } from "node:path";

export async function publishGlottologSnapshot({
  dataDirectory,
  manifestPath,
  records,
  manifest,
  recordsPerShard = 2000,
  renameFile = rename,
}) {
  if (!Array.isArray(records)) throw new TypeError("records must be an array.");
  if (!manifest || typeof manifest !== "object" || Array.isArray(manifest)) {
    throw new TypeError("manifest must be an object.");
  }
  if (!Number.isInteger(recordsPerShard) || recordsPerShard < 1) {
    throw new TypeError("recordsPerShard must be a positive integer.");
  }

  const parentDirectory = resolve(dirname(dataDirectory));
  const liveDirectory = resolve(dataDirectory);
  const liveManifest = resolve(manifestPath);
  if (resolve(dirname(liveManifest)) !== parentDirectory) {
    throw new Error("Snapshot data and manifest must share the same parent directory.");
  }

  await mkdir(parentDirectory, { recursive: true });
  const stagingRoot = await mkdtemp(resolve(parentDirectory, ".glottolog-languoid-inventory-stage-"));
  let retainStagingRoot = false;

  try {
    const stagedDirectory = resolve(stagingRoot, "records");
    const stagedManifest = resolve(stagingRoot, "manifest.json");
    const backupDirectory = resolve(stagingRoot, "previous-records");
    const backupManifest = resolve(stagingRoot, "previous-manifest.json");
    await mkdir(stagedDirectory, { recursive: true });

    const recordFiles = [];
    for (let start = 0; start < records.length; start += recordsPerShard) {
      const subset = records.slice(start, start + recordsPerShard);
      const fileName = "records-" + String(recordFiles.length + 1).padStart(3, "0") + ".json";
      await writeFile(resolve(stagedDirectory, fileName), JSON.stringify(subset) + "\n", "utf8");
      recordFiles.push({
        path: "data/" + basename(liveDirectory) + "/" + fileName,
        record_count: subset.length,
      });
    }

    const nextManifest = { ...manifest, record_files: recordFiles };
    await writeFile(stagedManifest, JSON.stringify(nextManifest, null, 2) + "\n", "utf8");

    let backedUpDirectory = false;
    let backedUpManifest = false;
    let installedDirectory = false;
    let installedManifest = false;

    try {
      if (await pathExists(liveDirectory)) {
        await renameFile(liveDirectory, backupDirectory);
        backedUpDirectory = true;
      }
      if (await pathExists(liveManifest)) {
        await renameFile(liveManifest, backupManifest);
        backedUpManifest = true;
      }

      await renameFile(stagedDirectory, liveDirectory);
      installedDirectory = true;
      await renameFile(stagedManifest, liveManifest);
      installedManifest = true;
    } catch (error) {
      const rollbackErrors = [];
      const attempt = async (operation) => {
        try { await operation(); }
        catch (rollbackError) { rollbackErrors.push(rollbackError); }
      };

      if (installedManifest) await attempt(() => rm(liveManifest, { force: true }));
      if (installedDirectory) await attempt(() => rm(liveDirectory, { recursive: true, force: true }));
      if (backedUpManifest) await attempt(() => renameFile(backupManifest, liveManifest));
      if (backedUpDirectory) await attempt(() => renameFile(backupDirectory, liveDirectory));

      if (rollbackErrors.length > 0) {
        retainStagingRoot = true;
        throw new AggregateError(
          [error, ...rollbackErrors],
          "Snapshot replacement failed and rollback was incomplete. Recovery files were retained at " + stagingRoot,
        );
      }
      throw error;
    }

    return { recordCount: records.length, recordFiles };
  } finally {
    if (!retainStagingRoot) await rm(stagingRoot, { recursive: true, force: true });
  }
}

async function pathExists(path) {
  try {
    await access(path);
    return true;
  } catch (error) {
    if (error && error.code === "ENOENT") return false;
    throw error;
  }
}
