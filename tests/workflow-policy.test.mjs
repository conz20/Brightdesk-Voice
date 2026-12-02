import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const workflow = fs.readFileSync(
  new URL('../.github/workflows/repository-foundation.yml', import.meta.url),
  'utf8'
);
const packageJson = JSON.parse(
  fs.readFileSync(new URL('../package.json', import.meta.url), 'utf8')
);
const rustToolchain = fs.readFileSync(
  new URL('../rust-toolchain.toml', import.meta.url),
  'utf8'
);
const policyScript = fs.readFileSync(
  new URL('../scripts/check-workflow-policy.sh', import.meta.url),
  'utf8'
);

test('Voice catalogue CI uses only the approved private macOS runner', () => {
  assert.match(workflow, /runs-on:\s*\[self-hosted,\s*macOS,\s*ARM64\]/);
  assert.doesNotMatch(workflow, /runs-on:\s*(ubuntu-latest|windows-latest|macos-latest)/);
});

test('Node.js and Rust pins match the latest approved stable baselines', () => {
  assert.equal(packageJson.engines.node, '26.14.0');
  assert.match(workflow, /node-version:\s*26\.14\.0/);
  assert.match(rustToolchain, /^channel = "1\.100\.1"$/m);
  assert.match(workflow, /toolchain:\s*1\.100\.1/);
  assert.ok(policyScript.includes('node-version: 26\\.14\\.0'));
  assert.ok(policyScript.includes('toolchain: 1\\.100\\.1'));
});

test('Voice catalogue CI retains read-only permissions and pinned actions', () => {
  assert.match(workflow, /permissions:\s*\n\s+contents:\s*read/);
  assert.match(workflow, /actions\/checkout@[a-f0-9]{40}/);
  assert.match(workflow, /actions\/setup-node@[a-f0-9]{40}/);
  assert.match(workflow, /dtolnay\/rust-toolchain@[a-f0-9]{40}/);
  assert.doesNotMatch(workflow, /contents:\s*write|npm publish|gh release create|git push/);
});

test('Voice CI queues pending work and does not rewrite source or push commits', () => {
  assert.match(workflow, /cancel-in-progress:\s*false/);
  assert.match(workflow, /queue:\s*max/);
  assert.equal(
    fs.existsSync(new URL('../.github/workflows/format-rust-toolchain.yml', import.meta.url)),
    false
  );
});
