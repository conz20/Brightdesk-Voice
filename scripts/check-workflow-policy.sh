#!/usr/bin/env bash
set -euo pipefail

workflow=".github/workflows/repository-foundation.yml"
test -s "$workflow"

grep -Fxq '    runs-on: [self-hosted, macOS, ARM64]' "$workflow"
grep -Eq '^  contents: read$' "$workflow"
grep -Eq '^  cancel-in-progress: trueif grep -Eq '^  queue: maxgrep -Eq 'actions/checkout@[0-9a-f]{40}' "$workflow"
grep -Eq 'dtolnay/rust-toolchain@[0-9a-f]{40}' "$workflow"

if grep -Eq 'runs-on: (ubuntu-latest|windows-latest|macos-latest|ubuntu-[0-9]+|windows-[0-9]+|macos-[0-9]+)' "$workflow"; then
  echo "Hosted runner labels are not permitted for this private workflow." >&2
  exit 1
fi

if grep -Eq 'contents: write|npm publish|gh release create|git push' "$workflow"; then
  echo "Publishing or write permissions are not permitted in the foundation workflow." >&2
  exit 1
fi

printf '%s\n' "Voice workflow runner, permissions, latest-run concurrency and pinned-action policy passed."
 "$workflow"
grep -Eq '^  queue: max$' "$workflow"
grep -Eq 'actions/checkout@[0-9a-f]{40}' "$workflow"
grep -Eq 'dtolnay/rust-toolchain@[0-9a-f]{40}' "$workflow"

if grep -Eq 'runs-on: (ubuntu-latest|windows-latest|macos-latest|ubuntu-[0-9]+|windows-[0-9]+|macos-[0-9]+)' "$workflow"; then
  echo "Hosted runner labels are not permitted for this private workflow." >&2
  exit 1
fi

if grep -Eq 'contents: write|npm publish|gh release create|git push' "$workflow"; then
  echo "Publishing or write permissions are not permitted in the foundation workflow." >&2
  exit 1
fi

printf '%s\n' "Voice workflow runner, permissions, queue and pinned-action policy passed."
 "$workflow"; then
  echo "Do not queue obsolete commits; keep only the current branch verification." >&2
  exit 1
fi
grep -Eq 'actions/checkout@[0-9a-f]{40}' "$workflow"
grep -Eq 'dtolnay/rust-toolchain@[0-9a-f]{40}' "$workflow"

if grep -Eq 'runs-on: (ubuntu-latest|windows-latest|macos-latest|ubuntu-[0-9]+|windows-[0-9]+|macos-[0-9]+)' "$workflow"; then
  echo "Hosted runner labels are not permitted for this private workflow." >&2
  exit 1
fi

if grep -Eq 'contents: write|npm publish|gh release create|git push' "$workflow"; then
  echo "Publishing or write permissions are not permitted in the foundation workflow." >&2
  exit 1
fi

printf '%s\n' "Voice workflow runner, permissions, queue and pinned-action policy passed."
 "$workflow"
grep -Eq '^  queue: max$' "$workflow"
grep -Eq 'actions/checkout@[0-9a-f]{40}' "$workflow"
grep -Eq 'dtolnay/rust-toolchain@[0-9a-f]{40}' "$workflow"

if grep -Eq 'runs-on: (ubuntu-latest|windows-latest|macos-latest|ubuntu-[0-9]+|windows-[0-9]+|macos-[0-9]+)' "$workflow"; then
  echo "Hosted runner labels are not permitted for this private workflow." >&2
  exit 1
fi

if grep -Eq 'contents: write|npm publish|gh release create|git push' "$workflow"; then
  echo "Publishing or write permissions are not permitted in the foundation workflow." >&2
  exit 1
fi

printf '%s\n' "Voice workflow runner, permissions, queue and pinned-action policy passed."
