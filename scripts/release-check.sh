#!/usr/bin/env bash
# リリースの前に、バージョン、タグ、変更の記録が一致することを検査する。
#
#   bash scripts/release-check.sh                      バージョンだけを検査する
#   bash scripts/release-check.sh v0.1.0 notes.md      タグと CHANGELOG.md も検査し、リリースノートを notes.md に書く
#
# - `crates/` の全部の crate と、`[workspace.dependencies]` のバージョンが、`[workspace.package]` の `version` と一致する
# - タグが `v<バージョン>` と一致する
# - `CHANGELOG.md` に `## <バージョン>` の節がある。この節の内容をリリースノートにする
#
# 必要なもの: cargo、jq

set -euo pipefail

cd "$(dirname "$0")/.."

tag=${1:-}
notes=${2:-}
failed=0

metadata=$(cargo metadata --format-version 1 --locked --no-deps)
version=$(sed -n '/^\[workspace.package\]$/,/^\[/ s/^version = "\(.*\)"$/\1/p' Cargo.toml)
if [ -z "$version" ]; then
  echo '!!! no version in [workspace.package] of Cargo.toml' >&2
  exit 1
fi
echo "workspace version: $version"

while read -r name crate_version; do
  if [ "$crate_version" != "$version" ]; then
    printf '!!! %s is %s, not %s\n' "$name" "$crate_version" "$version"
    failed=1
  fi
done < <(printf '%s' "$metadata" | jq -r '.workspace_root as $root | .packages[] | select(.manifest_path | startswith($root + "/crates/")) | "\(.name) \(.version)"')

while read -r requirement; do
  if [ "$requirement" != "$version" ]; then
    printf '!!! [workspace.dependencies] asks for %s, not %s\n' "$requirement" "$version"
    failed=1
  fi
done < <(sed -n '/^\[workspace.dependencies\]$/,/^\[/ s/.*path = "crates\/[^"]*", version = "\([^"]*\)".*/\1/p' Cargo.toml)

if [ -n "$tag" ]; then
  if [ "$tag" != "v$version" ]; then
    printf '!!! the tag %s is not v%s\n' "$tag" "$version"
    failed=1
  fi
  # バージョンは ASCII だけなので、`LC_ALL=C` を指定してバイトで比べる。
  section=$(LC_ALL=C awk -v version="$version" '
    /^## / { inside = (index($0, "## " version) == 1) && (substr($0, length("## " version) + 1, 1) !~ /[0-9.]/); next }
    inside { print }
  ' CHANGELOG.md)
  if [ -z "$(printf '%s' "$section" | tr -d '[:space:]')" ]; then
    printf '!!! CHANGELOG.md has no section "## %s" with text\n' "$version"
    failed=1
  elif [ -n "$notes" ]; then
    printf '%s\n' "$section" > "$notes"
    echo "release notes: $notes"
  fi
fi

exit "$failed"
