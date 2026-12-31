import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const workflow = readFileSync(new URL("../.github/workflows/dependency-usage.yml", import.meta.url), "utf8");

test("Voice dependency audit pins cargo-machete and its official archive digest", () => {
  assert.ok(workflow.includes("cargo-machete 0.10.1"));
  assert.ok(workflow.includes("https://github.com/bnjbvr/cargo-machete/releases/download/v0.10.1/cargo-machete-v0.10.1-x86_64-unknown-linux-musl.tar.gz"));
  assert.ok(workflow.includes("785d381985140ffa172246d82089adeb7f2eb9c774d961c48f77a4494023afb5"));
  assert.ok(workflow.includes("--with-metadata ."));
});

test("Voice dependency audit pins OSV Scanner and scans the committed lockfile", () => {
  assert.ok(workflow.includes("OSV-Scanner 2.8.1"));
  assert.ok(workflow.includes("https://github.com/google/osv-scanner/releases/download/v2.8.1/osv-scanner_linux_amd64"));
  assert.ok(workflow.includes("57f5f728d1d2e5fe74c38e9e900d3ce707316b206360cfc3a798eb997d183b1f"));
  assert.ok(workflow.includes("scan source --lockfile=Cargo.lock"));
});

test("Voice dependency audits use pinned Rust and read-only repository permissions", () => {
  assert.ok(workflow.includes("toolchain: 1.100.1"));
  assert.ok(workflow.includes("permissions:\\n  contents: read"));
  assert.ok(workflow.includes("pull_request:"));
  assert.ok(workflow.includes("branches: [main]"));
  assert.ok(!workflow.includes("contents: write"));
  assert.ok(!workflow.includes("--fix"));
});
