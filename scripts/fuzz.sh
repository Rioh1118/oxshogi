#!/usr/bin/env bash
# 入力によって panic しないこと（要件 17）を、cargo-fuzz で検査する。
#
#   bash scripts/fuzz.sh <対象> <秒>      例: bash scripts/fuzz.sh jkf 300
#   bash scripts/fuzz.sh --list           対象の一覧
#
# 必要なもの: cargo-fuzz（`cargo install cargo-fuzz --locked`）、jq、Python、nightly の Rust。
# nightly のバージョンは、環境変数 `FUZZ_TOOLCHAIN` で指定できる（既定は `nightly`）。
#
# 最初の入力は、題材から `fuzz/seeds/<対象>/` に毎回作る。実行中に見つけた入力は `fuzz/corpus/<対象>/` に残り、
# 次の実行でも使う。panic した入力は `fuzz/artifacts/<対象>/` に残る。

set -euo pipefail

cd "$(dirname "$0")/.." || exit 1

targets=(jkf kif ki2 csa sfen usi_move csa_move text_moves detect)

if [ "${1:-}" = "--list" ]; then
  printf '%s\n' "${targets[@]}"
  exit 0
fi

# libFuzzer は 0 秒を無制限とみなすため、受け付けない。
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

# 標準入力の1行を JSON の文字列として読み、1つのファイルにする。
write_lines_as_files() {
  local n=0 line
  while IFS= read -r line; do
    printf '%s' "$line" | jq -rj . > "$seeds/$n"
    n=$((n + 1))
  done
}

data=crates/oxshogi/data
case "$target" in
  jkf)
    cp "$data"/tests/*/*.json "$seeds/"
    for expected in "$data"/expected/subjects/*/*.json; do
      jq -c '.jkf' "$expected" > "$seeds/expected-$(basename "$(dirname "$expected")")-$(basename "$expected")"
    done
    dictionary=jkf ;;
  # この対象には、入力のうち UTF-8 として読める部分だけが渡るため、Shift_JIS の題材を UTF-8 に変換する。
  kif | ki2 | csa)
    # iconv の SHIFT_JIS は、Windows の拡張文字を読めないことがあるため、cp932 で読む。
    python3 -I - "$seeds" "$data/tests/$target"/*."$target" "$data/tests/$target"/*."${target}u" <<'PY'
import pathlib, sys
seeds = pathlib.Path(sys.argv[1])
for subject in map(pathlib.Path, sys.argv[2:]):
    # `.csau` の題材はないため、シェルが展開しなかったパターンが渡される。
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
  # 文字コードの判定も検査するため、題材を変換しない。
  detect) cp "$data"/tests/*/*.* "$seeds/"; dictionary=kifu ;;
  # 局面を使う対象では、入力の1行目が SFEN、2行目以降が読む文字列になる（tests/support/entries.rs）。
  sfen)
    jq -c '[.calls["Position.sfen"][].this] | unique[]' "$data/expected/calls/position.json" | write_lines_as_files
    dictionary=sfen ;;
  # この対象は、USI の指し手と棋譜の両方を読む。
  usi_move)
    {
      jq -c '.calls["Position.createMoveByUSI"][] | .this + "\n" + .args[0]' "$data/expected/calls/position.json"
      jq -c '.calls["static Record.newByUSI"][] | .args[0]' "$data/expected/calls/record.json"
    } | write_lines_as_files
    dictionary=sfen ;;
  csa_move)
    jq -c '.calls.parseCSAMove[] | .args[0] + "\n" + .args[1]' "$data/expected/calls/csa.json" | write_lines_as_files
    dictionary=kifu ;;
  text_moves)
    {
      # 2行目は、直前の指し手の USI。駒を打つ手では、駒の種類を全部 `P` にする。
      jq -c 'def sq: "\(.[0])\([96 + .[1]] | implode)";
        .calls.parseMoves[]
        | (.args[2] | if . == null then "" elif (.from | type) == "array" then (.from | sq) + (.to | sq) else "P*" + (.to | sq) end) as $last
        | .args[0] + "\n" + $last + "\n" + .args[1]' "$data/expected/calls/text.json"
      # 読み筋を読む関数の入力。1行目が SFEN、2行目が読み筋になる。
      jq -c '.calls.parsePV[] | .args[0] + "\n" + .args[1]' "$data/expected/calls/text.json"
    } | write_lines_as_files
    dictionary=kifu ;;
esac

# `--debug-assertions` は、整数のオーバーフローを panic にする。付けないと、誤った値のまま処理が続く。
# `-timeout` は、1つの入力に 10 秒より長くかかると失敗にする。処理時間が入力の大きさの2乗に比例する箇所を見つける。
cd fuzz
exec cargo "+${FUZZ_TOOLCHAIN:-nightly}" fuzz run --debug-assertions "$target" \
  "corpus/$target" "seeds/$target" -- \
  -max_total_time="$seconds" \
  -timeout=10 \
  -dict="dictionaries/$dictionary.dict" \
  -artifact_prefix="artifacts/$target/" \
  -print_final_stats=1
