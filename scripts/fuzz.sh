#!/usr/bin/env bash
# panic しないこと（要件 17）の遅い段を、1つの対象について決めた秒数だけ流す。
#
#   bash scripts/fuzz.sh <対象> <秒>      例: bash scripts/fuzz.sh jkf 300
#   bash scripts/fuzz.sh --list           対象の一覧
#
# 要るもの: cargo-fuzz（`cargo install cargo-fuzz --locked`）、nightly（`FUZZ_TOOLCHAIN` で選ぶ。既定は `nightly`）、jq。
# `rust-toolchain.toml` は変えない。`cargo +<nightly> fuzz` が、その呼び出しだけ nightly にする。
#
# 初めの corpus は題材の全部で、流すたびに `fuzz/seeds/<対象>/` に作り直す。見つけて広げた corpus は
# `fuzz/corpus/<対象>/` に残り、commit しない。panic した入力は `fuzz/artifacts/<対象>/` に残る。

set -euo pipefail

cd "$(dirname "$0")/.." || exit 1

targets=(jkf kif ki2 csa sfen usi_move csa_move text_moves detect legacy_kif legacy_ki2 legacy_csa legacy_jkf)

if [ "${1:-}" = "--list" ]; then
  printf '%s\n' "${targets[@]}"
  exit 0
fi

# 0 秒は libFuzzer では上限なしになるので受けない。
if [ $# -ne 2 ] || ! [[ $2 =~ ^[1-9][0-9]*$ ]]; then
  printf 'usage: bash scripts/fuzz.sh <target> <seconds>   (targets: %s)\n' "${targets[*]}" >&2
  exit 2
fi
target=$1
seconds=$2

case " ${targets[*]} " in
  *" $target "*) ;;
  *) printf 'unknown target: %s (targets: %s)\n' "$target" "${targets[*]}" >&2; exit 2 ;;
esac

seeds=fuzz/seeds/$target
rm -rf "$seeds"
mkdir -p "$seeds" "fuzz/corpus/$target" "fuzz/artifacts/$target"

# 1つの値を1つのファイルにする。名前は通し番号。
write_lines_as_files() {
  local n=0 line
  while IFS= read -r line; do
    printf '%s' "$line" | jq -rj . > "$seeds/$n"
    n=$((n + 1))
  done
}

data=crates/oxshogi/data
case "$target" in
  jkf | legacy_jkf)
    cp "$data"/tests/*/*.json "$seeds/"
    for golden in "$data"/tsshogi/*/*.json; do
      jq -c '.jkf' "$golden" > "$seeds/tsshogi-$(basename "$(dirname "$golden")")-$(basename "$golden")"
    done
    dictionary=jkf ;;
  # 新しい読み手の対象は文字列を受け、libFuzzer のバイト列のうち UTF-8 として読める先頭しか渡らない。Shift_JIS の
  # 題材は UTF-8 にしてから種にする。取り込んだ読み手の対象はバイト列を受けるので、そのまま種にする。
  kif | ki2 | csa)
    # iconv の SHIFT_JIS は題材の字（Windows の拡張）を読めないことがあるので、cp932 で読む。
    python3 -I - "$seeds" "$data/tests/$target"/*."$target" "$data/tests/$target"/*."${target}u" <<'PY'
import pathlib, sys
seeds = pathlib.Path(sys.argv[1])
for subject in map(pathlib.Path, sys.argv[2:]):
    # CSA には `.csau` の題材が無く、展開されなかったパターンがそのまま渡る。
    if not subject.exists():
        continue
    data = subject.read_bytes()
    try:
        data.decode("utf-8")
    except UnicodeDecodeError:
        data = data.decode("cp932").encode("utf-8")
    (seeds / subject.name).write_bytes(data)
PY
    dictionary=kifu ;;
  # 文字コードの判定から流すので、題材をバイト列のまま種にする。
  detect) cp "$data"/tests/*/*.* "$seeds/"; dictionary=kifu ;;
  legacy_kif) cp "$data"/tests/kif/*.kif "$data"/tests/kif/*.kifu "$seeds/"; dictionary=kifu ;;
  legacy_ki2) cp "$data"/tests/ki2/*.ki2 "$data"/tests/ki2/*.ki2u "$seeds/"; dictionary=kifu ;;
  legacy_csa) cp "$data"/tests/csa/*.csa "$seeds/"; dictionary=kifu ;;
  # 局面を受ける入口の入力は、1行目が局面の SFEN、2行目から後ろが入口に渡す文字列（tests/support/entries.rs）。
  sfen)
    jq -c '[.calls["Position.sfen"][].this] | unique[]' "$data/tsshogi-calls/position.json" | write_lines_as_files
    dictionary=sfen ;;
  # 棋譜の USI の文字列（tsshogi の `Record.newByUSI` の入力）も種にする。この対象は両方の入口に流す。
  usi_move)
    {
      jq -c '.calls["Position.createMoveByUSI"][] | .this + "\n" + .args[0]' "$data/tsshogi-calls/position.json"
      jq -c '.calls["static Record.newByUSI"][] | .args[0]' "$data/tsshogi-calls/record.json"
    } | write_lines_as_files
    dictionary=sfen ;;
  csa_move)
    jq -c '.calls.parseCSAMove[] | .args[0] + "\n" + .args[1]' "$data/tsshogi-calls/csa.json" | write_lines_as_files
    dictionary=kifu ;;
  text_moves)
    {
      # 2行目は直前の手の USI（tests/support/entries.rs の text_moves）。打つ手の駒は P にする。
      jq -c 'def sq: "\(.[0])\([96 + .[1]] | implode)";
        .calls.parseMoves[]
        | (.args[2] | if . == null then "" elif (.from | type) == "array" then (.from | sq) + (.to | sq) else "P*" + (.to | sq) end) as $last
        | .args[0] + "\n" + $last + "\n" + .args[1]' "$data/tsshogi-calls/text.json"
      # 読み筋の入口（tests/support/entries.rs の pv）の種。1行目が局面、2行目が読み筋。この対象は両方の入口に流す。
      jq -c '.calls.parsePV[] | .args[0] + "\n" + .args[1]' "$data/tsshogi-calls/text.json"
    } | write_lines_as_files
    dictionary=kifu ;;
esac

# --debug-assertions: release でも整数の溢れを panic として見つける。WASM の release では溢れは panic せず、黙って違う値になる。
# -timeout: 1つの入力に 10 秒より長くかかったら落とす。入力の大きさの2乗で遅くなる処理を拾う。
cd fuzz
exec cargo "+${FUZZ_TOOLCHAIN:-nightly}" fuzz run --debug-assertions "$target" \
  "corpus/$target" "seeds/$target" -- \
  -max_total_time="$seconds" \
  -timeout=10 \
  -dict="dictionaries/$dictionary.dict" \
  -artifact_prefix="artifacts/$target/" \
  -print_final_stats=1
