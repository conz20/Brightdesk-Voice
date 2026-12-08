import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const workflow = fs.readFileSync(
  new URL('../.github/workflows/repository-foundation.yml', import.meta.url),
  'utf8'
);
const policy = fs.readFileSync(
  new URL('../scripts/check-workflow-policy.sh', import.meta.url),
  'utf8'
);
const packageJson = JSON.parse(fs.readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
const rustToolchain = fs.readFileSync(new URL('../rust-toolchain.toml', import.meta.url), 'utf8');

test('Voice foundation CI uses a GitHub-hosted Linux runner and no personal device', () => {
  assert.match(workflow, /runs-on:\s*ubuntu-latest/);
  assert.doesNotMatch(workflow, /self-hosted|macOS|macos-latest|windows-latest/);
});

test('Voice foundation CI uses the approved stable Node.js and read-only pinned actions', () => {
  assert.match(workflow, /permissions:\s*\n\s+contents:\s*read/);
  assert.match(workflow, /actions\/checkout@[a-f0-9]{40}/);
  assert.match(workflow, /actions\/setup-node@[a-f0-9]{40}/);
  assert.match(workflow, /node-version:\s*26\.14\.0/);
  assert.match(workflow, /toolchain:\s*1\.100\.1/);
  assert.equal(packageJson.engines.node, '26.14.0');
  assert.match(rustToolchain, /channel = \'1\.100\.1\'/);
  assert.match(policy, /runs-on: ubuntu-latest/);
  assert.ok(policy.includes("self-hosted|macOS|macos-latest|windows-latest"));
  assert.doesNotMatch(workflow, /contents:\s*write|npm publish|gh release create|git push/);
});

test('Voice CI queues multiple pending runs instead of replacing older pending runs', () => {
  assert.match(workflow, /cancel-in-progress:\s*false/);
  assert.match(workflow, /queue:\s*max/);
});
