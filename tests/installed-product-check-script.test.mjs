import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';

const script = fs.readFileSync(
  new URL('../scripts/check-installed-product.cjs', import.meta.url),
  'utf8'
);
const manager = fs.readFileSync(
  new URL('../packages/bridge-contract/conversion-manager.js', import.meta.url),
  'utf8'
);

test('the Voice window clears both rights boxes whenever it redraws the selected model', () => {
  // This is why the installed check cannot tick the boxes once and wait.
  const redraw = manager.slice(manager.indexOf('function renderSelectedModel()'));
  assert.match(redraw, /elements\.licenseConfirmed\.checked = false;/);
  assert.match(redraw, /elements\.voiceConfirmed\.checked = false;/);
});

test('the installed check ticks any cleared rights box on every try while it waits to approve', () => {
  const start = script.indexOf('await until("the approve button"');
  assert.notEqual(start, -1, 'the check waits for the approve button');
  const wait = script.slice(start, script.indexOf(');', start));
  // A slow Intel Mac redrew the model after the boxes were ticked, so the button never enabled.
  assert.match(wait, /await tick\(voice, "license-confirmed"\)/);
  assert.match(wait, /await tick\(voice, "voice-confirmed"\)/);
  assert.match(wait, /await enabled\(voice, "approve-model"\)/);
  const before = script.slice(script.indexOf('step("the installed engine read the model")'), start);
  assert.doesNotMatch(before, /click\(voice, "(license|voice)-confirmed"\)/, 'no one-off ticks before the wait');
});

test('ticking a box only clicks it when it is clear', () => {
  const tick = script.split('\n').find((line) => line.startsWith('const tick = '));
  assert.ok(tick, 'the check defines tick');
  // A click on a ticked box would clear it again.
  assert.match(tick, /if \(!box\.checked\) box\.click\(\); return box\.checked;/);
});
