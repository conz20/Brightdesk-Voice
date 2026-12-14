#!/usr/bin/env bash
set -euo pipefail

workflow=".github/workflows/repository-foundation.yml"
test -s "$workflow"

grep -Fxq '    runs-on: ubuntu-latest' "$workflow"
grep -Fq 'confirm_included_compute_available' "$workflow"
grep -Fq 'default: false' "$workflow"
grep -Fxq '    if: inputs.confirm_included_compute_available == true' "$workflow"
grep -Eq '^  workflow_dispatch:' "$workflow"

if grep -Eq '^  (pull_request|push):' "$workflow"; then
  echo "Automatic private Actions execution is not permitted; use the owner-confirmed manual gate." >&2
  exit 1
fi
grep -Eq '^  contents: read$' "$workflow"
grep -Fxq '  cancel-in-progress: false' "$workflow"
grep -Fxq '  queue: max' "$workflow"
grep -Eq 'actions/checkout@[0-9a-f]{40}' "$workflow"
grep -Eq 'actions/setup-node@[0-9a-f]{40}' "$workflow"
grep -Eq 'node-version: 26\.15\.0' "$workflow"
grep -Eq 'toolchain: 1\.100\.1' "$workflow"
grep -Eq 'dtolnay/rust-toolchain@[0-9a-f]{40}' "$workflow"

if grep -Eq 'runs-on:.*(self-hosted|macOS|ARM64)' "$workflow"; then
  echo "Self-hosted or macOS-specific runner labels are not permitted for this hosted Linux workflow." >&2
  exit 1
fi

if grep -Eq 'contents: write|npm publish|gh release create|git push' "$workflow"; then
  echo "Publishing or write permissions are not permitted in the foundation workflow." >&2
  exit 1
fi

if test -e ".github/workflows/format-rust-toolchain.yml"; then
  echo "A workflow must not rewrite and push Rust formatting changes automatically." >&2
  exit 1
fi

printf '%s\n' "Voice workflow manual included-compute gate, GitHub-hosted Ubuntu, read-only permissions, toolchain, concurrency and pinned-action policy passed."
