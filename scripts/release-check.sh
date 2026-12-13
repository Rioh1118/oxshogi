#!/usr/bin/env bash
# 出す前に、版とタグと変更の記録がそろっているかを見る。出す workflow（`.github/workflows/release.yml`）が走らせる。
#
#   bash scripts/release-check.sh                      版がそろっているかだけを見る（タグを打つ前）
#   bash scripts/release-check.sh v0.1.0 notes.md      加えて、タグと版の一致と CHANGELOG.md の節を見て、節を notes.md に書く
#
# 見ること:
#   - workspace の全部の crate（`tools/` を除く）の版が、`[workspace.package]` の版と同じ
#   - `[workspace.dependencies]` の crate どうしの依存の `version` が、同じ版を指す
#   - タグが `v<版>`
#   - `CHANGELOG.md` に `## <版>` で始まる見出しがある。その節を Release の本文にする
# 要るもの: cargo、jq。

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
  # 見出しから次の同じ深さの見出しの前までを、見出しを除いて写す。版は ASCII なので、バイトで比べる。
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
