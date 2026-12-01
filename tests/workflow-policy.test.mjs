import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const workflow = fs.readFileSync(
  new URL('../.github/workflows/repository-foundation.yml', import.meta.url),
  'utf8'
);

test('Voice catalogue CI runs on a GitHub-hosted Ubuntu runner', () => {
  assert.match(workflow, /runs-on:\s*ubuntu-latest/);
  assert.doesNotMatch(workflow, /runs-on:\s*\[.*self-hosted/);
});

test('Voice catalogue CI retains read-only permissions and pinned actions', () => {
  assert.match(workflow, /permissions:\s*\n\s+contents:\s*read/);
  assert.match(workflow, /actions\/checkout@[a-f0-9]{40}/);
  assert.match(workflow, /actions\/setup-node@[a-f0-9]{40}/);
  assert.match(workflow, /node-version:\s*26\.14\.0/);
  assert.doesNotMatch(workflow, /contents:\s*write|npm publish|gh release create|git push/);
});

test('Voice CI queues multiple pending runs instead of replacing older pending runs', () => {
  assert.match(workflow, /cancel-in-progress:\s*false/);
  assert.match(workflow, /queue:\s*max/);
});
