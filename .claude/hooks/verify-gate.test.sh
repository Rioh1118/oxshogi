#!/usr/bin/env bash
# verify-gate.sh の判定の関数を、関数ごとの `expect_*` の表で固定する。
# 検証されずに通ることは、余分に検証が走ることより危険が大きいので、検証されずに通る書き方を並べる。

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

# 見落としてはいけないもの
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

# オプションの値に空白が入っても commit まで届くこと。届かないとゲートは
# deny も検証もせずに通す。
expect_match CATCH "git -c 'user.name=A B' commit -m x"
expect_match CATCH 'git -c "user.name=A B" commit -m x'
expect_match CATCH "git -C '/tmp/My Books/repo' commit -m x"
expect_match CATCH 'git -C "/tmp/My Books/repo" commit -m x'
expect_match CATCH "git --work-tree '/tmp/My Books/r' --git-dir '/tmp/My Books/r/.git' commit -m x"

# 行を跨ぐ書き方も拾う
expect_match CATCH "$(printf 'git \\\n  commit -m x')"
expect_match CATCH "$(printf 'git -C /tmp/other \\\n  commit -m x')"

# git の書き方にパス修飾や引用が付く形
expect_match CATCH '/usr/bin/git commit -m x'
expect_match CATCH "'git' commit -m x"
expect_match CATCH '\git commit -m x'

# `-c` の次のトークンが設定名として消費されるので、`a` がサブコマンドになり
# commit へ到達しない。検証せずに通しても検証されないコミットは生まれない。
expect_match SKIP 'git -c user.name a commit'

# commit 以外にもコミットを作るサブコマンドがある。見落とすと、出来たツリーが
# 一度も検証されないままコミットが増える。
expect_match CATCH 'git revert --no-edit HEAD'
expect_match CATCH 'git cherry-pick abc123'
expect_match CATCH 'git merge --no-ff feature'
expect_match CATCH 'git rebase --continue'
expect_match CATCH 'git rebase main'
expect_match CATCH 'git am /tmp/x.patch'
expect_match CATCH 'git pull'
expect_match CATCH 'git pull --rebase origin main'

# コミットは作らないが、語彙に当たるので拾う（誤発火の側）
expect_match CATCH 'git merge --abort'

# commit ではないもの
expect_match SKIP 'git add -A'
expect_match SKIP 'git log --oneline'
expect_match SKIP 'npm run commit-helper'
expect_match SKIP 'echo commit'

# alias で付けた別名も拾うこと。`git ci` は書き方が利用者の設定で決まるので、
# 表は fixture（GATE_EXTRA_VERBS）で固定する。実際の設定に依存させると、
# alias を持たない環境では何も守らないテストになる。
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

# alias の解決そのものを見る表。`GATE_EXTRA_VERBS` は解決ロジックを丸ごと
# 差し替える seam なので、それでは展開先を辿る動きを固定できない。
# GIT_CONFIG_GLOBAL に fixture を置いて、実際の設定に依存させずに回す。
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
# 展開先が別の alias のときも辿ること。1周で止めると acp が検証されずに通る
expect_alias_resolution "ci|acp" "[alias]
	ci = commit
	acp = !f() { git ci -m \"\$1\"; }; f
	st = status"
expect_alias_resolution "" "[alias]
	st = status
	co = checkout"

# 値に改行が入る alias も拾う。取りこぼすと、その alias が検証されずに通る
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

# 呼び出しとして切り出せない書き方は、最後の catch-all で拾って deny 側へ落とす。
expect_mentions CATCH '$(which git) commit -m x'
expect_mentions CATCH 'x=git; $x commit -m y'
expect_mentions SKIP 'npm run commit-helper'
expect_mentions SKIP 'git log --oneline'
expect_mentions SKIP 'echo commit'

# hook が何もせずに通すか（PASS）、検証か deny に回すか（STOP）。commit でないのに止めると作業の手が止まり、
# commit を作るのに通すと検証されない commit ができる。alias は利用者の設定（`ci` = commit）に合わせて固定する。
expect_stop() {
  local want=$1 command=$2
  local got=PASS
  ( GATE_EXTRA_VERBS=ci; gate_matches_commit "$command" || gate_mentions_commit "$command" ) && got=STOP
  if [ "$got" != "$want" ]; then
    printf 'FAIL  期待 %s / 実際 %s : %s\n' "$want" "$got" "$command"
    failures=$((failures + 1))
  fi
}

# パスの一部の語は git のサブコマンドにならない
expect_stop PASS 'git add .github/workflows/ci.yml crates/oxshogi/src/lib.rs'
expect_stop PASS 'git add docs/ci/merge.md'
expect_stop STOP 'git ci -m x'
expect_stop STOP '$(which git) ci -m x'
expect_stop STOP 'x=git; $x "commit" -m y'

# 区切りを引用した heredoc を cat や tee でファイルへ書くだけのコマンドは、本文を何も走らせない
expect_stop PASS "$(printf "cat >> .claude/plans/x/judgments.md <<'EOF'\n- git commit の前の検査が止めた\n- git merge は検証する\nEOF")"
expect_stop PASS "$(printf "tee -a notes.md <<\"EOF\"\ngit rebase main の話\nEOF\n")"
# 区切りを引用しない heredoc は本文の \$(…) を走らせる
expect_stop STOP "$(printf 'cat >> notes.md <<EOF\n$(git commit -m x)\nEOF')"
# 書いたものを同じコマンドで走らせる、パイプで渡す
expect_stop STOP "$(printf "cat > s.sh <<'EOF'\ngit commit -m x\nEOF\nbash s.sh")"
expect_stop STOP "$(printf "cat <<'EOF' | sh\ngit commit -m x\nEOF")"
expect_stop STOP "$(printf "cat > s.sh <<'EOF' && bash s.sh\ngit commit -m x\nEOF")"
# Python などに渡す heredoc は本文がコードで、commit を作れる。文字列に書いただけかは見分けられないので止める
expect_stop STOP "$(printf "python3 - <<'EOF'\nimport subprocess\nsubprocess.run(['git', 'commit', '-m', 'x'])\nEOF")"
expect_stop STOP "$(printf "python3 - <<'EOF'\nprint('git commit の数')\nEOF")"

# gh の引数の文字列は gh が受け取るだけで、手元で走らない
expect_stop PASS 'gh pr create --title "fix: merge の衝突の印を消す" --body "git の履歴に残る"'
expect_stop PASS "gh pr create --title 'docs: pull request の書き方' --body 'git commit の前の検査'"
expect_stop PASS 'git push -u origin docs/x && gh pr create --title "docs: merge の印を消す" --body "git の話"'
expect_stop PASS 'gh pr create --title "fix: merge の印" --label "bug" --body "git の話"'
# 文字列の中で本当にコマンドが走る形と、gh の外で文字列を走らせる形は止める
expect_stop STOP 'gh pr create --title x --body "$(git commit -m y)"'
expect_stop STOP "gh pr view 1; sh -c 'git commit -m x'"
expect_stop STOP "$(printf "gh pr view 1\nsh -c 'git commit -m x'")"
expect_stop STOP "gh pr view 1 && bash -c 'git merge feature'"
# gh と git push にも、引用の中身を手元で走らせる引数がある。走らせうるものは許す形から外す
expect_stop STOP "git push --receive-pack='git commit -am x; git-receive-pack' . HEAD:refs/heads/tmp"
expect_stop STOP "git push --exec='git commit -am x; git-receive-pack' . HEAD:refs/heads/tmp"
expect_stop STOP "gh alias set --shell c 'git commit -am x'"
expect_stop STOP "gh config set editor 'sh -c \"git commit -am x\"'"
# 種類の違う引用符を組み合わせると、正規表現が引用の外のコマンドまで引用の中身と読む
expect_stop STOP "gh pr view \"x='b\" ; git commit -am x ; gh pr view ' z'"

# 語の前後に \ や {} を書いても、シェルは同じ語に展開する
expect_stop STOP 'git \commit -am x'
expect_stop STOP 'git${IFS}commit -am x'
expect_stop STOP 'git {commit,} -am x'
expect_stop STOP 'git \merge feature'
expect_stop STOP 'git \ci -m x'

# heredoc の区切りの後の行は走る。後ろにもう一度区切りの行があっても、本文には戻らない
expect_stop STOP "$(printf "cat > f <<'EOF'\nhello\nEOF\ngit commit -am x\nEOF")"

# merge は commit を作るので、switch と1行に並べても検証に回す（deny ではなく、起点のツリーを検証する）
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

# 宛先が自明な形。起点の作業ディレクトリで commit が1つだけ走る。
expect_dir "$here" 'git commit -m x' "$here"
expect_dir "$here" 'git commit -m "fix: 直した"' "$here"
expect_dir "$here" 'git add -A && git commit -m x' "$here"
# git の書き方にパス修飾や引用が付いても、宛先は起点のまま（deny にはならない）
expect_dir "$here" '/usr/bin/git commit -m x' "$here"
# 語1つを引用した 'git' は呼び出しの一部なので、空白を含まない引用は潰さない
expect_dir "$here" "'git' commit -m x" "$here"
# メッセージ本文に git commit と書いただけで「呼び出しが2つ」と数えないこと。
# ゲートの説明を書いたコミットほど止まる形になる。
expect_dir "$here" 'git commit -m "fix: git commit の検出を直す"' "$here"
expect_dir "$here" "git commit -m 'docs: git rebase の話'" "$here"
# 単一引用符の中では何も走らないので、$ を含んでいても潰してよい
expect_dir "$here" "git commit -m 'fix: 値段は \$5 だが git commit の話'" "$here"
[ -n "$other" ] && expect_dir "$other" 'git commit -m x' "$other"
expect_dir "$here" 'git switch main; git merge --ff-only fix/x' "$here"

# 宛先が自明でない書き方は、検証せずに通すのではなく deny 側へ落とす。宛先を変える書き方には
# 際限が無く、文字列から読み取ろうとすると間違える。ここに並ぶ書き方が増えても deny のままでよい。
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
# 引用の中で本当にコマンドが走る形は、潰さずに数える
expect_dir "" 'git commit -m "$(cd /tmp && git commit -m x)"' "$here"
# 語中のアポストロフィを引用の開始と読むと、そこから次の ' までが消えて
# 間の cd と2つ目の呼び出しが見えなくなる
expect_dir "" 'git commit -m "don'"'"'t" && cd /tmp && git commit -m "won'"'"'t"' "$here"
expect_dir "" "GIT_DIR=$target/.git GIT_WORK_TREE=$target git commit -m x" "$here"
expect_dir "" "GIT_INDEX_FILE=/tmp/i git commit -m x" "$here"
expect_dir "" 'nohup git commit -m x' "$here"
expect_dir "" 'ssh host git commit -m x' "$here"
# commit の手前に置いてよいのは git の呼び出しだけ。止めるものを並べる形は、次の書き方に追いつけない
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

# 途中の操作を終えるだけの呼び出しは、commit を作らないので検証しない。競合を抱えたツリーでは
# 検証が必ず落ちるので、検証を求めると操作を終える手段が無くなる。
expect_teardown EXEMPT 'git rebase --abort'
expect_teardown EXEMPT 'git merge --abort'
expect_teardown EXEMPT 'git cherry-pick --skip'
expect_teardown EXEMPT 'git am --quit'
expect_teardown EXEMPT 'git revert --abort'
expect_teardown EXEMPT 'git rebase --edit-todo'
# `--continue` は commit を作る
expect_teardown VERIFY 'git rebase --continue'
expect_teardown VERIFY 'git merge --continue'
# 後ろに別の呼び出しが続くものは免除しない。免除すると、後ろの commit まで検証されずに通る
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
# 同じリポジトリの別のワークツリーには、同じ検証を当てる。手元にワークツリーが無くても走るよう、
# 一時のリポジトリとそのワークツリーで見る
scratch=$(mktemp -d)
git init -q "$scratch/repo"
git -C "$scratch/repo" -c user.name=test -c user.email=test@example.invalid commit -q --allow-empty -m init
git -C "$scratch/repo" worktree add -q "$scratch/worktree"
expect_in_project INSIDE "$scratch/worktree" "$scratch/repo"
# 別のリポジトリには scripts/verify.sh が無く、このリポジトリの検証を当てると必ず落ちる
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

# どのファイル種別でどの検証を選ぶか。
expect_kinds "rust" "crates/oxshogi/src/lib.rs"
expect_kinds "rust" "crates/oxshogi/src/parser/kif.rs"
# 依存を替えると、触っていないコードがコンパイルできなくなりうる
expect_kinds "rust" "Cargo.toml"
expect_kinds "rust" "crates/oxshogi/Cargo.toml"
expect_kinds "rust" "Cargo.lock"
expect_kinds "rust" "rust-toolchain.toml"
# lint の判定を変える
expect_kinds "rust" "crates/oxshogi/clippy.toml"
# clippy --all-targets がコンパイルするので、src/ の外も検証が要る
expect_kinds "rust" "crates/oxshogi/benches/parse.rs"
expect_kinds "rust" "crates/oxshogi/examples/kif2jkf.rs"
# テストが読む棋譜と期待値。拡張子が .md でも .json でも、変えればテストの結果が変わる
expect_kinds "rust" "crates/oxshogi/data/tests/kif/simple.json"
expect_kinds "rust" "crates/oxshogi/data/tests/kif/simple.kif"
# 検証スクリプト自身と件数の床。壊したスクリプトや下げた床をコミットしようとすると、それ自身が落ちる
expect_kinds "rust" "scripts/verify.sh"
expect_kinds "rust" "scripts/test-count-floor"
# このゲート自身を決めるファイル
expect_kinds "gate" ".claude/hooks/verify-gate.sh"
expect_kinds "gate" ".claude/hooks/verify-gate.test.sh"
# 検証せずに通してよいもの。文書は .md だけで、テストの結果を変えない
expect_kinds "" "README.md"
expect_kinds "" "CLAUDE.md"
expect_kinds "" "REVIEW.md"
expect_kinds "" "docs/spec/30-kif.md"
expect_kinds "" "docs/issues/README.md"
expect_kinds "" ".github/workflows/ci.yml"
# 引用符付きのパスは -z で読むので、ここへは素のまま来る
expect_kinds "rust" "crates/oxshogi/src/dir with space/a.rs"

if [ "$failures" -eq 0 ]; then
  echo "verify-gate: 全て期待どおり"
  exit 0
fi

printf 'verify-gate: %d件が期待と違う\n' "$failures"
exit 1
