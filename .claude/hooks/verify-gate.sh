#!/usr/bin/env bash
# Bash ツールの PreToolUse hook。`git commit` の前に、変更したファイルの種類に応じた検証を実行し、失敗したら commit を拒否する。
#
# 検証を省略する手段は用意しない。用意すると、検証に失敗した commit を作れるようになる。

set -uo pipefail

# heredoc の本文をファイルに書くだけのコマンドなら、本文を除いて1行目だけを返す。他のコマンドは、そのまま返す。
#
# 本文に書いた `git commit` を呼び出しと判定するのを防ぐ。対象は、区切りを引用した heredoc を cat か tee に渡す形だけ。
# 他の形では、本文が実行されることがある（verify-gate.test.sh の `expect_stop`）。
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
        # 区切りより後の行は実行される。その後に区切りと同じ行があっても、本文ではない。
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

# 判定の grep は1行ずつ調べるため、`git \` の後で改行したコマンドも1行にする。
gate_flatten() {
  gate_drop_data_heredoc "$1" | sed -E 's/\\$//' | tr '\n' ' '
}

gate_empty_quotes() {
  sed -E 's/(^|[[:space:]=])"[^"`$]*[[:space:]][^"`$]*"([[:space:];\&|)]|$)/\1""\2/g' \
    | sed -E "s/(^|[[:space:]=])'[^']*[[:space:]][^']*'([[:space:];\&|)]|\$)/\1''\2/g"
}

# 空白を含む引用の中身を除く。commit のメッセージに書いた `git commit` を、呼び出しと数えるのを防ぐ。
# 除く条件は、verify-gate.test.sh の `expect_dir` を参照。
gate_strip_quotes() {
  gate_flatten "$1" | gate_empty_quotes
}

# 引用の中身を実行しないコマンドだけなら真を返す。
#
# `sh -c '…'` のように中身を実行するコマンドは全部を列挙できないため、実行しない `gh pr`、`gh issue`、`git push` だけを認める。
# 改行もコマンドの区切りなので、`;` に置き換えてから引用の中身を除く。
gate_quotes_are_data() {
  local stripped unpaired
  stripped=$(gate_drop_data_heredoc "$1" \
    | awk '{ if (sub(/\\$/, "")) printf "%s ", $0; else printf "%s;", $0 }' \
    | gate_empty_quotes)

  case "$stripped" in
    *'$('*|*'`'*|*'<('*|*'>('*|*--receive-pack*|*--exec*) return 1 ;;
  esac

  # 対にならない引用符が残る場合は、正規表現が引用の範囲を誤って判定している。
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

# commit を作ることがある git のサブコマンド。
#
# `commit` 以外が作る内容は、実行する前には検証できない。それでも含めるのは、`-C` や複数の呼び出しがある場合に拒否するため。
GATE_COMMIT_VERB_BASE='commit|revert|cherry-pick|merge|rebase|am|pull'

# 展開すると commit を作る alias の名前を返す。別の alias を使う alias もあるため、見つからなくなるまで繰り返す。
#
# 環境変数 `GATE_EXTRA_VERBS` があれば、git の設定の代わりにその値を使う。テストで alias を固定するために使う。
gate_alias_verbs() {
  if [ -n "${GATE_EXTRA_VERBS+set}" ]; then
    printf '%s' "$GATE_EXTRA_VERBS"
    return 0
  fi

  local config known="$GATE_COMMIT_VERB_BASE" found="" added=1

  # 値に改行を含む alias があるため、`-z` で読む。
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

# 毎回求め直す。コマンド置換の中で呼ばれるため、結果を変数に保存しても残らない。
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

# `git` と、commit を作る語の両方があれば真を返す。呼び出しと判定できない書き方を、検証せずに通すのを防ぐ。
#
# `ci.yml` や `docs/merge.md` のように、パスの一部になっている語は数えない。
# `git \commit` や `git {commit,}` も同じ語に展開されるため、語の前後を空白と引用符に限定しない。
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

# commit するワークツリーのルートを返す。確実に決められなければ空を返し、呼び出し側が拒否する。
#
# 決められるのは、commit を作る呼び出しが1つだけで、その前に git の呼び出ししかなく、どれもディレクトリを指定しない場合。
# Bash ツールの作業ディレクトリは hook と異なることがあるため、起点を引数で受け取る。
gate_target_dir() {
  local command=$1 base=${2:-$PWD} call flat prefix

  call=$(gate_commit_call "$command")
  [ -n "$call" ] || return 0

  # 2つ以上あると、別のワークツリーに commit することがある。
  [ "$(gate_commit_count "$command")" -eq 1 ] || return 0

  case "$call" in
    *-C*|*--git-dir*|*--work-tree*|*--namespace*) return 0 ;;
  esac

  flat=$(gate_strip_quotes "$command")
  prefix=${flat%"$call"*}
  # 空の文字列も1行として grep に渡すため、改行を付ける。
  printf '%s\n' "$prefix" \
    | grep -Eq '^[[:space:]]*(git[[:space:]]+[^;&|()<>]*(&&|;)[[:space:]]*)*$' \
    || return 0

  case "$prefix" in
    *-C*|*--git-dir*|*--work-tree*) return 0 ;;
  esac

  git -C "$base" rev-parse --show-toplevel 2>/dev/null
}

# 変更したファイルのパスから、実行する検証の種類（`rust`、`gate`）を空白で区切って返す。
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

# 途中の操作を終了するだけで、commit を作らない呼び出しなら真を返す。
gate_is_teardown() {
  gate_flatten "$1" \
    | grep -Eq '^[[:space:]]*git[[:space:]]+(rebase|merge|cherry-pick|am|revert)[[:space:]]+--(abort|quit|skip|edit-todo)[[:space:]]*$'
}

# `target` と `home` が同じリポジトリなら真を返す。`--git-common-dir` で比べるため、別のワークツリーでも真になる。
gate_in_project() {
  local target=$1 home=$2 target_dir home_dir
  [ -n "$target" ] || return 1
  target_dir=$(git -C "$target" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 1
  home_dir=$(git -C "$home" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || return 1
  [ -n "$target_dir" ] && [ "$target_dir" = "$home_dir" ]
}

# この hook があるワークツリーのルート。
GATE_HOME=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)

# テストでは、関数の定義だけを読み込む。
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

# `git commit -a` にも対応するため、インデックスとワークツリーの両方の変更を調べる。
#
# `-z` がないと、空白や ASCII 以外の文字を含むパスが引用符で囲まれ、拡張子を判定できない。
# `-z` では、名前の変更が、新しいパスと元のパスの2つに分かれる。`.rs` を別の拡張子に変えた場合も検証するため、両方を調べる。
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
