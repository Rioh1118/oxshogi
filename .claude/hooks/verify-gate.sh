#!/usr/bin/env bash
# PreToolUse(Bash) の hook。変えたファイルの種類で検証を選んで走らせ、落ちたら `git commit` を
# permissionDecision: deny で止める。検証を飛ばす手段は置かない。置けば、検証を通らない commit が通る。

set -uo pipefail

# コマンド全体が、区切りを引用した heredoc を cat か tee でファイルへ書くだけのものなら、本文を除いた
# 1行目を返し、そうでなければコマンドをそのまま返す。本文に書いた `git commit` を呼び出しと数えると、
# 判断の記録を追記するだけで止まる。本文を除いてよい形の理由は verify-gate.test.sh の expect_stop の表にある。
gate_drop_data_heredoc() {
  local command=$1 head body line delimiter ended=0
  local word="[^[:space:];&|<>()\$\`'\"\\\\]+"
  local re="^[[:space:]]*(cat|tee)([[:space:]]+$word|[[:space:]]*>>?[[:space:]]*$word)*[[:space:]]*<<-?[[:space:]]*(['\"])([A-Za-z_][A-Za-z0-9_]*)(['\"])([[:space:]]*>>?[[:space:]]*$word)?[[:space:]]*\$"

  head=${command%%$'\n'*}
  body=${command#*$'\n'}
  if [ "$head" != "$command" ] && [[ $head =~ $re ]] && [ "${BASH_REMATCH[3]}" = "${BASH_REMATCH[5]}" ]; then
    delimiter=${BASH_REMATCH[4]}
    while IFS= read -r line || [ -n "$line" ]; do
      if [ "$ended" -eq 1 ]; then
        # 区切りの後に何か書いてあれば、それは走る。後ろに区切りと同じ行があっても本文には戻らない
        [ -z "${line//[[:space:]]/}" ] || { ended=2; break; }
      elif [ "${line#"${line%%[!	]*}"}" = "$delimiter" ]; then
        ended=1
      fi
    done <<EOF
$body
EOF
    if [ "$ended" -eq 1 ]; then
      printf '%s' "$head"
      return 0
    fi
  fi
  printf '%s' "$command"
}

# 判定は行ごとの grep なので、`git \` と改行で分けた commit は1行にしないと拾えない。
gate_flatten() {
  gate_drop_data_heredoc "$1" | sed -E 's/\\$//' | tr '\n' ' '
}

gate_empty_quotes() {
  sed -E 's/(^|[[:space:]=])"[^"`$]*[[:space:]][^"`$]*"([[:space:];\&|)]|$)/\1""\2/g' \
    | sed -E "s/(^|[[:space:]=])'[^']*[[:space:]][^']*'([[:space:];\&|)]|\$)/\1''\2/g"
}

# 空白を含む引用の中身を空にする。commit のメッセージに書いた `git commit` を呼び出しと数えると、
# ゲートの話を書いた commit ほど止まる。潰す条件の理由は verify-gate.test.sh の expect_dir の表にある。
gate_strip_quotes() {
  gate_flatten "$1" | gate_empty_quotes
}

# 引用の中身を受け取るのが、手元で走らせない gh の PR と Issue のサブコマンドと git push だけか。
# `sh -c '…'` のように文字列を走らせるコマンドは際限が無いので、走らせないものを並べる。
# 改行もコマンドの区切りなので、区切りとして残してから引用を潰す。
gate_quotes_are_data() {
  local stripped unpaired
  stripped=$(gate_drop_data_heredoc "$1" \
    | awk '{ if (sub(/\\$/, "")) printf "%s ", $0; else printf "%s;", $0 }' \
    | gate_empty_quotes)

  case "$stripped" in
    *'$('*|*'`'*|*'<('*|*'>('*|*--receive-pack*|*--exec*) return 1 ;;
  esac

  # 潰した後に対になっていない引用符が残るなら、正規表現が引用の境目を読み違えている。
  unpaired=$(printf '%s' "$stripped" | sed -E "s/\"[^\"'\$\`]*\"//g; s/'[^'\"]*'//g")
  case "$unpaired" in
    *\'*|*\"*) return 1 ;;
  esac

  ! printf '%s\n' "$stripped" | tr ';&|' '\n\n\n' \
    | grep -Ev '^[[:space:]]*$' \
    | grep -Evq '^[[:space:]]*(gh[[:space:]]+(pr|issue)[[:space:]]+(create|view|edit|comment|list|close|reopen|checks|diff|status|review)|git[[:space:]]+push)([[:space:]]|$)'
}

GATE_OPT_VALUE="('[^']*'|\"[^\"]*\"|(\\\\.|[^[:space:]])+)"
GATE_GIT_OPT="(--?(C|c|git-dir|work-tree|namespace|super-prefix)([[:space:]]+|=)$GATE_OPT_VALUE|-[^[:space:]]+)"
GATE_GIT_WORD="['\"\\\\]*[^[:space:];&|()]*git['\"]?"

# commit を作りうる git のサブコマンド。`commit` 以外が作るツリーはコマンドの前には無く、検証できない。
# 語に入れておけば、`-C` 付きや複数の呼び出しのときに deny になる。
GATE_COMMIT_VERB_BASE='commit|revert|cherry-pick|merge|rebase|am|pull'

# git の設定から、展開先に commit を作る語を含む alias の名前を、増えなくなるまで集める。
# 環境変数 `GATE_EXTRA_VERBS` が定義されていれば、git の設定を読まずにその値を使い、空なら alias は無いとする。
# テストで alias を固定するため。
gate_alias_verbs() {
  if [ -n "${GATE_EXTRA_VERBS+set}" ]; then
    printf '%s' "$GATE_EXTRA_VERBS"
    return 0
  fi

  local config known="$GATE_COMMIT_VERB_BASE" found="" added=1

  # 値の中の改行で1つの alias が複数の行に割れないよう、-z で読む。
  config=$(git config -z --get-regexp '^alias\.[^.]+$' 2>/dev/null \
    | tr '\n' ' ' | tr '\0' '\n') || return 0

  while [ "$added" -eq 1 ]; do
    added=0
    local names
    names=$(printf '%s\n' "$config" \
      | grep -E "(^|[^[:alnum:]_-])($known)([^[:alnum:]_-]|$)" \
      | sed -E 's/^alias\.([A-Za-z0-9_-]+).*/\1/' \
      | grep -E '^[A-Za-z0-9_-]+$')

    local name
    for name in $names; do
      case "|$found|" in
        *"|$name|"*) ;;
        *)
          found="${found:+$found|}$name"
          known="$known|$name"
          added=1
          ;;
      esac
    done
  done

  printf '%s' "$found"
}

# 呼び出しは全てコマンド置換の中で走り、変数に覚えてもサブシェルの終わりで消えるので、毎回組み立てる。
gate_commit_verb() {
  local aliases
  aliases=$(gate_alias_verbs)
  printf '%s' "($GATE_COMMIT_VERB_BASE${aliases:+|$aliases})"
}

gate_commit_call() {
  gate_strip_quotes "$1" \
    | grep -Eo "(^|[;&|(]|[[:space:]])$GATE_GIT_WORD([[:space:]]+$GATE_GIT_OPT)*[[:space:]]+$(gate_commit_verb)([[:space:]]|$)" \
    | tail -1
}

gate_matches_commit() {
  [ -n "$(gate_commit_call "$1")" ]
}

gate_commit_count() {
  gate_strip_quotes "$1" \
    | grep -Eo "(^|[;&|(]|[[:space:]])$GATE_GIT_WORD([[:space:]]+$GATE_GIT_OPT)*[[:space:]]+$(gate_commit_verb)([[:space:]]|$)" \
    | grep -c .
}

# `git` と commit を作る語を両方含むのに、呼び出しとして切り出せなかったか。判別できない書き方を、
# 検証も deny もせずに通さないための最後の catch-all。
# 語は、パスの一部（`ci.yml`、`docs/merge.md`）ならサブコマンドにならないので数えない。
# 境目を空白や引用符に絞ると、`git \commit` や `git {commit,}` のように展開で同じ語になる形が外れる。
gate_mentions_commit() {
  local text
  if gate_quotes_are_data "$1"; then
    text=$(gate_strip_quotes "$1")
  else
    text=$(gate_flatten "$1")
  fi
  printf '%s' "$text" | grep -Eq '(^|[^[:alnum:]_.-])git([^[:alnum:]_-]|$)' \
    && printf '%s' "$text" | grep -Eq "(^|[^[:alnum:]_./-])$(gate_commit_verb)([^[:alnum:]_./-]|\$)"
}

# commit されるツリーのルートを返す。宛先が自明な形でなければ空を返し、呼び出し側が deny する。
# 自明な形は、起点のディレクトリで、ディレクトリ指定の無い commit が1つだけ走り、その手前に
# ディレクトリ指定の無い git の呼び出ししか無いもの。
# 起点を引数で受けるのは、Bash の作業ディレクトリが呼び出しを跨いで残り、hook の作業ディレクトリと
# 合わないことがあるため。
gate_target_dir() {
  local command=$1 base=${2:-$PWD} call flat prefix

  call=$(gate_commit_call "$command")
  [ -n "$call" ] || return 0

  # commit を作る呼び出しが2つ以上あると、別々のツリーへ入りうる。
  [ "$(gate_commit_count "$command")" -eq 1 ] || return 0

  case "$call" in
    *-C*|*--git-dir*|*--work-tree*|*--namespace*) return 0 ;;
  esac

  flat=$(gate_strip_quotes "$command")
  prefix=${flat%"$call"*}
  # 空の prefix も1行として渡す。printf '%s' では行が無く、grep が必ず外れる。
  printf '%s\n' "$prefix" \
    | grep -Eq '^[[:space:]]*(git[[:space:]]+[^;&|()<>]*(&&|;)[[:space:]]*)*$' \
    || return 0

  case "$prefix" in
    *-C*|*--git-dir*|*--work-tree*) return 0 ;;
  esac

  git -C "$base" rev-parse --show-toplevel 2>/dev/null
}

# パスから、走らせる検証の種類（rust、gate）を空白区切りで返す。パスごとの理由は expect_kinds の表にある。
gate_kinds_for_path() {
  local path=$1 kinds=""

  case "$path" in
    *.rs|*Cargo.toml|*Cargo.lock|*clippy.toml|rust-toolchain.toml|crates/*/data/*|scripts/verify.sh|scripts/test-count-floor) kinds="rust" ;;
  esac
  case "$path" in
    .claude/hooks/*.sh) kinds="$kinds gate" ;;
  esac

  printf '%s' "${kinds# }"
}

# 途中の操作を終えるだけの呼び出しか。検証しない理由は expect_teardown の表にある。
gate_is_teardown() {
  gate_flatten "$1" \
    | grep -Eq '^[[:space:]]*git[[:space:]]+(rebase|merge|cherry-pick|am|revert)[[:space:]]+--(abort|quit|skip|edit-todo)[[:space:]]*$'
}

# commit 先が、このゲートを持つリポジトリか。`--git-common-dir` で比べるので、同じリポジトリの
# 別のワークツリーも当たる。どこに当てるかは expect_in_project の表にある。
gate_in_project() {
  local target=$1 home=$2 target_dir home_dir
  [ -n "$target" ] || return 1
  target_dir=$(git -C "$target" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 1
  home_dir=$(git -C "$home" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 1
  [ -n "$target_dir" ] && [ "$target_dir" = "$home_dir" ]
}

# ゲートが置かれたツリー（`.claude/hooks/` の2つ上）。
GATE_HOME=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)

# テストから読み込まれたときは、関数を定義して終わる。
[ "${GATE_LIB_ONLY:-0}" = "1" ] && return 0

payload=$(cat)
command=$(printf '%s' "$payload" | jq -r '.tool_input.command // ""')
cwd=$(printf '%s' "$payload" | jq -r '.cwd // ""')

if ! gate_matches_commit "$command"; then
  gate_mentions_commit "$command" || exit 0
  gate_unknown_spelling=1
fi

deny() {
  jq -n --arg reason "$1" '{
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      permissionDecision: "deny",
      permissionDecisionReason: $reason
    }
  }'
  exit 0
}

if [ "${gate_unknown_spelling:-0}" = "1" ]; then
  deny "検証ゲート: git commit の呼び出しを判別できなかった。

ディレクトリ指定の無い \`git commit\` 単体として、1行で実行すること。
commit でないなら、git と commit を作る語（commit、merge、alias など）を書いた文字列は、
区切りを引用した heredoc を cat でファイルへ書く呼び出しに分け、そのファイルを別の呼び出しで使うこと。"
fi

project_dir=$(gate_target_dir "$command" "${cwd:-$PWD}")
if [ -z "$project_dir" ]; then
  deny "検証ゲート: どのツリーへコミットするのか決められなかった。

別の呼び出しで対象のワークツリーへ移動してから、
ディレクトリ指定の無い \`git commit\` 単体として実行すること。
同じコマンドの中で cd / pushd / env / サブシェルを使わないこと。
1つのコマンドに commit を2つ以上並べないこと。"
fi

if ! gate_in_project "$project_dir" "$GATE_HOME"; then
  exit 0
fi

cd "$project_dir" || exit 0

# index と作業ツリーの両方を見る（`git commit -a` を取りこぼさない）。
# `--porcelain` は空白や非 ASCII を含むパスを引用符で囲み、拡張子の判定が外れるので、`-z` で読む。
# `-z` では名前の変更が "XY 新\0旧\0" の2つで来る。旧い方も読まないと、`.rs` を別の拡張子に
# 変える commit が Rust の変更と数えられない。
needs_rust=0
needs_gate=0
while IFS= read -r -d '' record; do
  status=${record:0:2}
  paths=${record:3}

  case "$status" in
    R*|C*)
      IFS= read -r -d '' original || original=""
      [ -n "$original" ] && paths="$paths
$original"
      ;;
  esac

  while IFS= read -r path; do
    [ -n "$path" ] || continue
    for kind in $(gate_kinds_for_path "$path"); do
      case "$kind" in
        rust) needs_rust=1 ;;
        gate) needs_gate=1 ;;
      esac
    done
  done <<EOF
$paths
EOF
done < <(git status --porcelain -z --untracked-files=no)

if gate_is_teardown "$command"; then
  needs_rust=0
  needs_gate=0
fi

if [ "$needs_rust" -eq 0 ] && [ "$needs_gate" -eq 0 ]; then
  exit 0
fi

run_gate() {
  local label=$1 out
  if ! out=$("${@:2}" 2>&1); then
    deny "検証ゲート失敗: ${label}

$(printf '%s' "$out" | tail -40)

コミットは実行していない。上を直してから再度コミットすること。
検証を飛ばして「完了」と報告しないこと。"
  fi
}

[ "$needs_gate" -eq 1 ] && run_gate "verify-gate.test.sh" bash .claude/hooks/verify-gate.test.sh
[ "$needs_rust" -eq 1 ] && run_gate "scripts/verify.sh" bash scripts/verify.sh

exit 0
