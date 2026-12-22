import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const workflow = fs.readFileSync(
  new URL('../.github/workflows/installed-product-check.yml', import.meta.url),
  'utf8'
);

test('the macOS check answers the terms a disk image can ask a person to accept', () => {
  const attach = workflow.split('\n').find((line) => /hdiutil attach/.test(line));
  assert.ok(attach, 'the macOS step opens the disk image with hdiutil attach');
  // Without an answer on its input, hdiutil cancels a disk image that carries terms.
  assert.match(attach, /<\s*<\(yes Y\)/);
  // The pager would otherwise wait on the terms text before the question is asked.
  assert.match(attach, /PAGER=true/);
});

test('the installed check covers Windows, Linux and macOS, leaving only the Suite out on macOS', () => {
  assert.match(workflow, /os:\s*\[Linux, Windows, macOS\]/);
  assert.match(workflow, /exclude:\s*\n(?:\s*#.*\n)*\s*- product: suite\s*\n\s*os: macOS/);
  assert.doesNotMatch(workflow, /matrix\.system/);
});

test('each package update ignores the Microsoft package server the runner lists', () => {
  const lines = workflow.split('\n');
  const updates = lines.flatMap((line, index) => (/apt-get update/.test(line) ? [index] : []));
  assert.ok(updates.length > 0, 'the check updates its package list');
  for (const index of updates) {
    // An outage on that server has failed the update even though no package comes from it.
    assert.match(lines[index - 1], /find \/etc\/apt\/sources\.list\.d -name 'microsoft\*' -delete/);
  }
});

test('the installer search reads every page of build results, newest first', () => {
  const lookup = workflow.split('\n').find((line) => /read -r .*run name/.test(line));
  assert.ok(lookup, 'the check looks up the newest installer');
  // Other builds have pushed an installer past the first 100 results, hiding it.
  assert.match(lookup, /gh api --paginate /);
  const filter = workflow.split('\n')[workflow.split('\n').indexOf(lookup) + 1];
  assert.match(filter, /\| sort \| tail -n 1\)$/);
});
