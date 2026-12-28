#!/usr/bin/env bash
# verify-gate.sh の関数を、関数ごとの `expect_*` の一覧で検査する。
# 検証せずに commit を通すことが最も危険なので、それが起こりうる書き方を重点的に並べる。

set -uo pipefail

cd "$(dirname "$0")/../.." || exit 1
GATE_LIB_ONLY=1 . .claude/hooks/verify-gate.sh

failures=0

expect_match() {
  local want=$1 command=$2
  local got=SKIP
  gate_matches_commit "$command" && got=CATCH
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "$want" "$got" "$command"
    failures=$((failures + 1))
  fi
}

# commit を作る呼び出し
expect_match CATCH 'git commit -m x'
expect_match CATCH 'git commit'
expect_match CATCH 'cd /x && git commit -m x'
expect_match CATCH 'git -C /tmp/wt commit -m x'
expect_match CATCH 'git -C/tmp/wt commit -m x'
expect_match CATCH 'git --git-dir=/tmp/x/.git commit -m x'
expect_match CATCH 'git --git-dir /tmp/x/.git commit -m x'
expect_match CATCH 'git --work-tree /tmp/x --git-dir /tmp/x/.git commit -m x'
expect_match CATCH 'git --namespace foo commit'
expect_match CATCH 'git -c user.name=a commit'
expect_match CATCH 'git -c foo.bar commit -m x'

# オプションの値に空白がある
expect_match CATCH "git -c 'user.name=A B' commit -m x"
expect_match CATCH 'git -c "user.name=A B" commit -m x'
expect_match CATCH "git -C '/tmp/My Books/repo' commit -m x"
expect_match CATCH 'git -C "/tmp/My Books/repo" commit -m x'
expect_match CATCH "git --work-tree '/tmp/My Books/r' --git-dir '/tmp/My Books/r/.git' commit -m x"

# 途中で改行する
expect_match CATCH "$(printf 'git \\\n  commit -m x')"
expect_match CATCH "$(printf 'git -C /tmp/other \\\n  commit -m x')"

# git をパスで指定するか、引用する
expect_match CATCH '/usr/bin/git commit -m x'
expect_match CATCH "'git' commit -m x"
expect_match CATCH '\git commit -m x'

# `-c` が `user.name` を受け取り、`a` がサブコマンドになるため、commit を作らない
expect_match SKIP 'git -c user.name a commit'

# `commit` 以外にも、commit を作るサブコマンドがある
expect_match CATCH 'git revert --no-edit HEAD'
expect_match CATCH 'git cherry-pick abc123'
expect_match CATCH 'git merge --no-ff feature'
expect_match CATCH 'git rebase --continue'
expect_match CATCH 'git rebase main'
expect_match CATCH 'git am /tmp/x.patch'
expect_match CATCH 'git pull'
expect_match CATCH 'git pull --rebase origin main'

# commit を作らないが、サブコマンドの名前だけで判定するため該当する
expect_match CATCH 'git merge --abort'

# commit を作らない
expect_match SKIP 'git add -A'
expect_match SKIP 'git log --oneline'
expect_match SKIP 'npm run commit-helper'
expect_match SKIP 'echo commit'

# 利用者の設定に依存しないように、alias の名前を `GATE_EXTRA_VERBS` で指定する。
expect_alias() {
  local want=$1 command=$2 verbs=$3
  local got=SKIP
  ( GATE_EXTRA_VERBS=$verbs gate_matches_commit "$command" ) && got=CATCH
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s（alias=%s）\n' "$want" "$got" "$command" "$verbs"
    failures=$((failures + 1))
  fi
}

expect_alias CATCH 'git ci -m x' 'ci'
expect_alias CATCH 'git cm -m x' 'ci|cm'
expect_alias SKIP 'git st' 'ci'
expect_alias SKIP 'git ci -m x' ''

# `gate_alias_verbs` が git の設定を読む処理は、`GATE_EXTRA_VERBS` を使うと実行されない。
# そのため、一時ファイルを `GIT_CONFIG_GLOBAL` に指定して検査する。
expect_alias_resolution() {
  local want=$1 config=$2
  local fixture got
  fixture=$(mktemp)
  printf '%s\n' "$config" > "$fixture"

  got=$(
    unset GATE_EXTRA_VERBS
    GIT_CONFIG_GLOBAL=$fixture GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1 \
      bash -c 'GATE_LIB_ONLY=1 . .claude/hooks/verify-gate.sh; gate_alias_verbs'
  )
  rm -f "$fixture"

  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "${want:-（無し）}" "${got:-（無し）}" "$config"
    failures=$((failures + 1))
  fi
}

expect_alias_resolution "ci" "[alias]
	ci = commit
	st = status"
# 別の alias を使う alias
expect_alias_resolution "ci|acp" "[alias]
	ci = commit
	acp = !f() { git ci -m \"\$1\"; }; f
	st = status"
expect_alias_resolution "" "[alias]
	st = status
	co = checkout"

# 値に改行を含む alias
expect_alias_resolution "acp" "[alias]
	acp = \"!f() { \\n git commit -m x \\n }; f\"
	st = status"

expect_mentions() {
  local want=$1 command=$2
  local got=SKIP
  gate_mentions_commit "$command" && got=CATCH
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "$want" "$got" "$command"
    failures=$((failures + 1))
  fi
}

# 呼び出しと判定できない書き方
expect_mentions CATCH '$(which git) commit -m x'
expect_mentions CATCH 'x=git; $x commit -m y'
expect_mentions SKIP 'npm run commit-helper'
expect_mentions SKIP 'git log --oneline'
expect_mentions SKIP 'echo commit'

# hook が何もしないなら PASS、検証か拒否をするなら STOP。alias の `ci` は commit とする。
expect_stop() {
  local want=$1 command=$2
  local got=PASS
  ( GATE_EXTRA_VERBS=ci; gate_matches_commit "$command" || gate_mentions_commit "$command" ) && got=STOP
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "$want" "$got" "$command"
    failures=$((failures + 1))
  fi
}

# パスの一部の語は、サブコマンドではない
expect_stop PASS 'git add .github/workflows/ci.yml crates/oxshogi/src/lib.rs'
expect_stop PASS 'git add docs/ci/merge.md'
expect_stop STOP 'git ci -m x'
expect_stop STOP '$(which git) ci -m x'
expect_stop STOP 'x=git; $x "commit" -m y'

# 区切りを引用した heredoc を cat か tee に渡す場合は、本文が実行されない
expect_stop PASS "$(printf "cat >> .claude/plans/x/judgments.md <<'EOF'\n- git commit の前の検査が止めた\n- git merge は検証する\nEOF")"
expect_stop PASS "$(printf "tee -a notes.md <<\"EOF\"\ngit rebase main の話\nEOF\n")"
# 区切りを引用しない heredoc では、本文の $(…) が実行される
expect_stop STOP "$(printf 'cat >> notes.md <<EOF\n$(git commit -m x)\nEOF')"
# 書いた内容を、同じコマンドの中で実行する
expect_stop STOP "$(printf "cat > s.sh <<'EOF'\ngit commit -m x\nEOF\nbash s.sh")"
expect_stop STOP "$(printf "cat <<'EOF' | sh\ngit commit -m x\nEOF")"
expect_stop STOP "$(printf "cat > s.sh <<'EOF' && bash s.sh\ngit commit -m x\nEOF")"
# 本文がプログラムとして実行される。commit を作るかどうかは区別できない
expect_stop STOP "$(printf "python3 - <<'EOF'\nimport subprocess\nsubprocess.run(['git', 'commit', '-m', 'x'])\nEOF")"
expect_stop STOP "$(printf "python3 - <<'EOF'\nprint('git commit の数')\nEOF")"

# gh は、引数の文字列を実行しない
expect_stop PASS 'gh pr create --title "fix: merge の衝突の印を消す" --body "git の履歴に残る"'
expect_stop PASS "gh pr create --title 'docs: pull request の書き方' --body 'git commit の前の検査'"
expect_stop PASS 'git push -u origin docs/x && gh pr create --title "docs: merge の印を消す" --body "git の話"'
expect_stop PASS 'gh pr create --title "fix: merge の印" --label "bug" --body "git の話"'
# 引用の中のコマンドが実行されるか、gh の後に別のコマンドが続く
expect_stop STOP 'gh pr create --title x --body "$(git commit -m y)"'
expect_stop STOP "gh pr view 1; sh -c 'git commit -m x'"
expect_stop STOP "$(printf "gh pr view 1\nsh -c 'git commit -m x'")"
expect_stop STOP "gh pr view 1 && bash -c 'git merge feature'"
# gh と git push にも、引数の文字列を実行するものがある
expect_stop STOP "git push --receive-pack='git commit -am x; git-receive-pack' . HEAD:refs/heads/tmp"
expect_stop STOP "git push --exec='git commit -am x; git-receive-pack' . HEAD:refs/heads/tmp"
expect_stop STOP "gh alias set --shell c 'git commit -am x'"
expect_stop STOP "gh config set editor 'sh -c \"git commit -am x\"'"
# 異なる種類の引用符が混ざると、引用の外のコマンドを、引用の中身と誤って判定しやすい
expect_stop STOP "gh pr view \"x='b\" ; git commit -am x ; gh pr view ' z'"

# `\` や `{}` を含んでいても、シェルは同じ語に展開する
expect_stop STOP 'git \commit -am x'
expect_stop STOP 'git${IFS}commit -am x'
expect_stop STOP 'git {commit,} -am x'
expect_stop STOP 'git \merge feature'
expect_stop STOP 'git \ci -m x'

# heredoc の区切りの後の行は実行される
expect_stop STOP "$(printf "cat > f <<'EOF'\nhello\nEOF\ngit commit -am x\nEOF")"

# merge は commit を作る
expect_stop STOP 'git switch main; git merge --ff-only fix/x'

expect_dir() {
  local want=$1 command=$2 base=$3
  local got
  got=$(gate_target_dir "$command" "$base")
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "${want:-（空）}" "${got:-（空）}" "$command"
    failures=$((failures + 1))
  fi
}

here=$(git rev-parse --show-toplevel)
other=$(git worktree list --porcelain | awk '/^worktree /{print $2}' | grep -v "^$here$" | head -1)

# commit するワークツリーが決まる
expect_dir "$here" 'git commit -m x' "$here"
expect_dir "$here" 'git commit -m "fix: 直した"' "$here"
expect_dir "$here" 'git add -A && git commit -m x' "$here"
expect_dir "$here" '/usr/bin/git commit -m x' "$here"
# 空白を含まない引用は、コマンドの一部なので除かない
expect_dir "$here" "'git' commit -m x" "$here"
# メッセージの中の `git commit` は、呼び出しと数えない
expect_dir "$here" 'git commit -m "fix: git commit の検出を直す"' "$here"
expect_dir "$here" "git commit -m 'docs: git rebase の話'" "$here"
# 単一引用符の中では、`$` があっても何も実行されない
expect_dir "$here" "git commit -m 'fix: 値段は \$5 だが git commit の話'" "$here"
[ -n "$other" ] && expect_dir "$other" 'git commit -m x' "$other"
expect_dir "$here" 'git switch main; git merge --ff-only fix/x' "$here"

# commit するワークツリーを変える書き方は全部を列挙できないため、確実に決められない場合は拒否する
target=${other:-/tmp}
expect_dir "" "git -C $target commit -m x" "$here"
expect_dir "" "git --work-tree $target --git-dir $target/.git commit -m x" "$here"
expect_dir "" 'git --git-dir=/tmp/x/.git commit -m x' "$here"
expect_dir "" "cd $target && git commit -m x" "$here"
expect_dir "" "cd '$target' && git commit -m x" "$here"
expect_dir "" "cd $target; git commit -m x" "$here"
expect_dir "" "cd $target&&git commit -m x" "$here"
expect_dir "" "(cd $target && git commit -m x)" "$here"
expect_dir "" "pushd $target && git commit -m x" "$here"
expect_dir "" "builtin cd $target && git commit -m x" "$here"
expect_dir "" "env -C $target git commit -m x" "$here"
expect_dir "" "env --chdir=$target git commit -m x" "$here"
expect_dir "" "sh -c 'cd $target && git commit -m x'" "$here"
expect_dir "" 'cd $TARGET && git commit -m x' "$here"
expect_dir "" 'cd ~/obs-shogi && git commit -m x' "$here"
expect_dir "" 'cd $(dirname /tmp/x) && git commit -m x' "$here"
expect_dir "" 'git commit -m a && git commit -m b' "$here"
# 引用の中のコマンドが実行される
expect_dir "" 'git commit -m "$(cd /tmp && git commit -m x)"' "$here"
# アポストロフィを引用の開始とみなすと、次の `'` までのコマンドを見落とす
expect_dir "" 'git commit -m "don'"'"'t" && cd /tmp && git commit -m "won'"'"'t"' "$here"
expect_dir "" "GIT_DIR=$target/.git GIT_WORK_TREE=$target git commit -m x" "$here"
expect_dir "" "GIT_INDEX_FILE=/tmp/i git commit -m x" "$here"
expect_dir "" 'nohup git commit -m x' "$here"
expect_dir "" 'ssh host git commit -m x' "$here"
# commit の前には、git の呼び出しだけを認める
expect_dir "" 'npm run build && git commit -m x' "$here"
expect_dir "" 'git commit -m x' /nonexistent/not-a-repo

expect_teardown() {
  local want=$1 command=$2
  local got=VERIFY
  gate_is_teardown "$command" && got=EXEMPT
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "$want" "$got" "$command"
    failures=$((failures + 1))
  fi
}

# 競合があるワークツリーでは検証が必ず失敗する。検証を求めると、操作を取り消せなくなる
expect_teardown EXEMPT 'git rebase --abort'
expect_teardown EXEMPT 'git merge --abort'
expect_teardown EXEMPT 'git cherry-pick --skip'
expect_teardown EXEMPT 'git am --quit'
expect_teardown EXEMPT 'git revert --abort'
expect_teardown EXEMPT 'git rebase --edit-todo'
# `--continue` は commit を作る
expect_teardown VERIFY 'git rebase --continue'
expect_teardown VERIFY 'git merge --continue'
# 後に続く commit も、検証せずに通すことになる
expect_teardown VERIFY 'git rebase --abort && git commit -m x'
expect_teardown VERIFY 'git commit -m x'

expect_in_project() {
  local want=$1 target=$2 home=${3:-$GATE_HOME}
  local got=OUTSIDE
  gate_in_project "$target" "$home" && got=INSIDE
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "$want" "$got" "${target:-（空）}"
    failures=$((failures + 1))
  fi
}

expect_in_project INSIDE "$here"
# 同じリポジトリの別のワークツリーも検証する
scratch=$(mktemp -d)
git init -q "$scratch/repo"
git -C "$scratch/repo" -c user.name=test -c user.email=test@example.invalid commit -q --allow-empty -m init
git -C "$scratch/repo" worktree add -q "$scratch/worktree"
expect_in_project INSIDE "$scratch/worktree" "$scratch/repo"
# 他のリポジトリには scripts/verify.sh がない
git init -q "$scratch/another"
expect_in_project OUTSIDE "$scratch/another"
expect_in_project OUTSIDE "$scratch/another" "$scratch/repo"
rm -rf "$scratch"
expect_in_project OUTSIDE ""
expect_in_project OUTSIDE /nonexistent/not-a-repo

expect_kinds() {
  local want=$1 path=$2
  local got
  got=$(gate_kinds_for_path "$path")
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "${want:-（無し）}" "${got:-（無し）}" "$path"
    failures=$((failures + 1))
  fi
}

expect_kinds "rust" "crates/oxshogi/src/lib.rs"
expect_kinds "rust" "crates/oxshogi/src/parser/kif.rs"
# 依存や lint の設定を変えると、他のファイルのコンパイルや lint が失敗することがある
expect_kinds "rust" "Cargo.toml"
expect_kinds "rust" "crates/oxshogi/Cargo.toml"
expect_kinds "rust" "Cargo.lock"
expect_kinds "rust" "rust-toolchain.toml"
expect_kinds "rust" "crates/oxshogi/clippy.toml"
# clippy の `--all-targets` は、`src/` の外もコンパイルする
expect_kinds "rust" "crates/oxshogi/benches/parse.rs"
expect_kinds "rust" "crates/oxshogi/examples/kif2jkf.rs"
# テストが読む棋譜
expect_kinds "rust" "crates/oxshogi/data/tests/kif/simple.json"
expect_kinds "rust" "crates/oxshogi/data/tests/kif/simple.kif"
# 検証のスクリプトと、テストの数の下限
expect_kinds "rust" "scripts/verify.sh"
expect_kinds "rust" "scripts/test-count-floor"
# この hook とそのテスト
expect_kinds "gate" ".claude/hooks/verify-gate.sh"
expect_kinds "gate" ".claude/hooks/verify-gate.test.sh"
# commit の前には検証しない。文書の使わない語は、CI の検証で見つける
expect_kinds "" "README.md"
expect_kinds "" "CLAUDE.md"
expect_kinds "" "REVIEW.md"
expect_kinds "" "docs/spec/30-kif.md"
expect_kinds "" "docs/issues/README.md"
expect_kinds "" ".github/workflows/ci.yml"
# 空白を含むパスも、引用符なしで渡される
expect_kinds "rust" "crates/oxshogi/src/dir with space/a.rs"

if [ "$failures" -eq 0 ]; then
  echo "verify-gate: 全て期待どおり"
  exit 0
fi

printf 'verify-gate: %d件が期待と違う\n' "$failures"
exit 1
