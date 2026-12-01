#!/usr/bin/env bash
set -euo pipefail

workflow=".github/workflows/repository-foundation.yml"
test -s "$workflow"

grep -Fxq '    runs-on: ubuntu-latest' "$workflow"
grep -Eq '^  contents: read$' "$workflow"
grep -Fxq '  cancel-in-progress: false' "$workflow"
grep -Fxq '  queue: max' "$workflow"
grep -Eq 'actions/checkout@[0-9a-f]{40}' "$workflow"
grep -Eq 'actions/setup-node@[0-9a-f]{40}' "$workflow"
grep -Eq 'node-version: 26\.14\.0' "$workflow"
grep -Eq 'dtolnay/rust-toolchain@[0-9a-f]{40}' "$workflow"

if grep -Eq 'runs-on:.*self-hosted' "$workflow"; then
  echo "Private self-hosted runners are not permitted for this workflow." >&2
  exit 1
fi

if grep -Eq 'contents: write|npm publish|gh release create|git push' "$workflow"; then
  echo "Publishing or write permissions are not permitted in the foundation workflow." >&2
  exit 1
fi

printf '%s\n' "Voice workflow GitHub-hosted runner, permissions, queued-run concurrency and pinned-action policy passed."
