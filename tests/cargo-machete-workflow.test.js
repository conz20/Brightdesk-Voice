import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const workflow = readFileSync(new URL("../.github/workflows/dependency-usage.yml", import.meta.url), "utf8");

test("Voice dependency audit pins cargo-machete and verifies the official binary digest", () => {
  assert.match(workflow, /cargo-machete 0\.10\.1/);
  assert.match(workflow, /releases\/download\/v0\.10\.1\/cargo-machete-v0\.10\.1-x86_64-unknown-linux-musl\.tar\.gz/);
  assert.match(workflow, /785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5/);
  assert.match(workflow, /--with-metadata \./);
});

test("Voice dependency audit stays read-only and follows the pinned Rust toolchain", () => {
  assert.match(workflow, /toolchain: 1\.100\.1/);
  assert.match(workflow, /permissions:\s*\n\s+contents:\s*read/);
  assert.match(workflow, /pull_request:/);
  assert.match(workflow, /push:\s*\n\s+branches: \[main\]/);
  assert.doesNotMatch(workflow, /contents:\s*write/);
});


test("Voice dependency workflow runs a checksum-pinned OSV vulnerability scan", () => {
  assert.ok(workflow.includes("OSV-Scanner 2.8.1"));
  assert.ok(workflow.includes("https://github.com/google/osv-scanner/releases/download/v2.8.1/osv-scanner_linux_amd64"));
  assert.ok(workflow.includes("57f5f728d1d2e5fe74c38e9e900d3ce707316b206360cfc3a798eb997d183b1f"));
  assert.ok(workflow.includes("scan source --lockfile=Cargo.lock"));
});
