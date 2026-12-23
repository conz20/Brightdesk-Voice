#!/usr/bin/env bash
# Installs one product's newest macOS build from main, uses voice conversion through its
# windows, and removes it again.
# Usage: scripts/check-installed-on-mac.sh <Product> <synthetic model file>
# Needs GH_TOKEN and the gh command. Runs on a Mac only.
set -euo pipefail

product="$1"
model="$2"
repository="conz20/Brightdesk-$product"
work="$(mktemp -d)"
mount="$work/mount"
installed=""
# All Brightdesk products share one Voice folder, and an approval saved there by one product
# carries over to the next. Each product is checked as if it were the first one installed.
shared_voice="$HOME/Library/Application Support/Brightdesk/Voice"
rm -rf "$shared_voice"

cleanup() {
  # Detaching fails harmlessly when the disk image was never attached or is already detached.
  if [ -d "$mount" ]; then hdiutil detach -quiet "$mount" 2>/dev/null || true; fi
  if [ -n "$installed" ]; then rm -rf "$installed"; fi
  rm -rf "$work" "$shared_voice"
}
trap cleanup EXIT

# Look through every page: other builds can push an installer past the newest 100 results.
run=""
name=""
read -r _ run name < <(gh api --paginate "repos/$repository/actions/artifacts?per_page=100" \
  --jq '.artifacts[] | select((.expired | not) and .workflow_run.head_branch == "main" and (.name | contains("document-engine") | not) and (.name | test("-(mac(os)?)(-voice-native)?$"; "i"))) | "\(.created_at) \(.workflow_run.id) \(.name)"' \
  | sort | tail -n 1) || true
if [ -z "$run" ] || [ "$run" = null ]; then
  echo "No macOS installer built from main for Brightdesk $product"
  exit 1
fi
echo "Testing $name from https://github.com/$repository/actions/runs/$run"
gh run download "$run" --repo "$repository" --name "$name" --dir "$work/installer"

dmg="$(find "$work/installer" -name 'Brightdesk-*.dmg' | head -1)"
if [ -z "$dmg" ]; then
  echo "No disk image in the download"
  exit 1
fi
mkdir "$mount"
# A disk image can show the Brightdesk terms and wait for agreement, as a person sees them.
# Answer Y; reading from `yes` this way keeps its broken-pipe exit out of the result.
PAGER=true hdiutil attach -nobrowse -readonly -mountpoint "$mount" "$dmg" < <(yes Y)
bundle="$(find "$mount" -maxdepth 1 -name 'Brightdesk*.app' | head -1)"
if [ -z "$bundle" ]; then
  echo "No product in the disk image"
  exit 1
fi
installed="/Applications/$(basename "$bundle")"
cp -R "$bundle" "$installed"
hdiutil detach "$mount"

executable="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$installed/Contents/Info.plist")"
program="$installed/Contents/MacOS/$executable"
echo "Installed $(basename "$installed") at $program"
SYNTHETIC_MODEL="$model" node scripts/check-installed-product.cjs "$program"

rm -rf "$installed"
if [ -e "$installed" ]; then
  echo "The product is still there after removing it"
  exit 1
fi
installed=""
echo "✓ uninstalled"
