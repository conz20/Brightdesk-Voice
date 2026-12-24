import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';

// A Windows checkout can turn line endings into CRLF; the files are checked as committed.
const readText = (url) => fs.readFileSync(url, 'utf8').replace(/\r\n/g, '\n');
const workflow = readText(new URL('../.github/workflows/installed-product-check.yml', import.meta.url));
const macScript = readText(new URL('../scripts/check-installed-on-mac.sh', import.meta.url));
const products = ['Pages', 'Sheets', 'Decks', 'Notes', 'Database', 'Forms', 'Lists', 'Planner', 'To-Do', 'Workspace'];

test('the macOS check answers the terms a disk image can ask a person to accept', () => {
  const attach = macScript.split('\n').find((line) => /hdiutil attach/.test(line));
  assert.ok(attach, 'the macOS check opens the disk image with hdiutil attach');
  // Without an answer on its input, hdiutil cancels a disk image that carries terms.
  assert.match(attach, /<\s*<\(yes Y\)/);
  // The pager would otherwise wait on the terms text before the question is asked.
  assert.match(attach, /PAGER=true/);
});

test('Windows and Linux check each product in its own job, the Suite included', () => {
  assert.match(workflow, /os:\s*\[Linux, Windows\]/);
  assert.match(workflow, /product:\s*\[Pages, Sheets, Decks, Notes, Database, Forms, Lists, Planner, To-Do, Workspace, suite\]/);
  assert.doesNotMatch(workflow, /matrix\.os == 'macOS'/);
  assert.doesNotMatch(workflow, /matrix\.system/);
});

test('each Mac checks all ten products in turn and reports every failure', () => {
  const start = workflow.indexOf('\n  installed-macos:\n');
  assert.notEqual(start, -1, 'the workflow has a single macOS job');
  const job = workflow.slice(start);
  // Hosted Macs are scarce; GitHub dropped most of ten separate Mac jobs before they started.
  // One job per kind of Mac, each looping over the products, needs only two machines.
  assert.match(job, /- chip: Apple Silicon\n\s+runner: macos-latest/);
  assert.match(job, /- chip: Intel\n\s+runner: macos-15-intel/);
  assert.match(job, /runs-on: \$\{\{ matrix\.runner \}\}/);
  assert.doesNotMatch(job, /product:/);
  assert.match(job, new RegExp(`for product in ${products.join(' ')}; do`));
  assert.match(job, /scripts\/check-installed-on-mac\.sh "\$product"/);
  // One product failing must not hide the others: the loop records it and fails at the end.
  assert.match(job, /failed\+=\("\$product"\)/);
  assert.match(job, /if \[ "\$\{#failed\[@\]\}" -gt 0 \]; then/);
  assert.doesNotMatch(job, /\bsuite\b/);
});

test('the macOS script can be run directly and stops on the first error', () => {
  // Git records the execute flag the Mac gets; Windows file modes carry none.
  const environment = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('GIT_')));
  const entry = execFileSync('git', ['ls-files', '--stage', '--', 'scripts/check-installed-on-mac.sh'], {
    cwd: new URL('..', import.meta.url),
    env: environment,
    encoding: 'utf8'
  });
  assert.match(entry, /^100755 /, 'scripts/check-installed-on-mac.sh is executable');
  assert.match(macScript, /^#!\/usr\/bin\/env bash\n/);
  assert.match(macScript, /^set -euo pipefail$/m);
  // The product is removed even when the check fails part-way.
  assert.match(macScript, /^trap cleanup EXIT$/m);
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
  for (const [where, text] of [['workflow', workflow], ['macOS script', macScript]]) {
    const lines = text.split('\n');
    const index = lines.findIndex((line) => /read -r .*run name/.test(line));
    assert.notEqual(index, -1, `the ${where} looks up the newest installer`);
    // Other builds have pushed an installer past the first 100 results, hiding it.
    assert.match(lines[index], /gh api --paginate /, where);
    const rest = lines.slice(index, index + 3).join('\n');
    assert.match(rest, /\| sort \| tail -n 1\)/, where);
  }
});

test('each product on a Mac starts without approvals left by the product before it', () => {
  // Products share one Voice folder; Pages approved the model and nine later products found the
  // approve button already off, so the check timed out for all of them.
  const shared = 'shared_voice="$HOME/Library/Application Support/Brightdesk/Voice"';
  assert.ok(macScript.includes(shared), 'the script names the shared Voice folder');
  const lines = macScript.split('\n');
  const cleared = lines.findIndex((line) => line === 'rm -rf "$shared_voice"');
  const checked = lines.findIndex((line) => line.includes('node scripts/check-installed-product.cjs'));
  assert.ok(cleared !== -1 && cleared < checked, 'the folder is cleared before the product is checked');
  assert.match(macScript, /rm -rf "\$work" "\$shared_voice"/, 'and again when the script exits');
  // It is the same folder the check puts the model in, as if it were the first one installed.
  const check = readText(new URL('../scripts/check-installed-product.cjs', import.meta.url));
  assert.match(check, /path\.join\(os\.homedir\(\), "Library", "Application Support"\)/);
  assert.match(check, /path\.join\(data, "Brightdesk", "Voice", "models"\)/);
});
