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
