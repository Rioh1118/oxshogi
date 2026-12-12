# Contributing

oxshogi の進め方。ブランチとマージの決まりは obs-shogi と同じにしている。

## 検証

```bash
bash scripts/verify.sh
```

fmt・clippy・test・doc を回し、通るテストの数が `scripts/test-count-floor` を下回っていないかを見る。CI も同じスクリプトを呼ぶ。
Claude Code で作業するときは、`git commit` の前に `.claude/hooks/verify-gate.sh` が同じものを走らせる。

## ブランチ・commit・PR

- ブランチは `<type>/<slug>`。type は feat / fix / refactor / docs / test / chore / perf / ci
- commit と PR のタイトルは `<type>: <description>`
- main へは PR で入れる。直接 push しない
- マージは squash だけ。PR のタイトルが main の commit の見出しに、PR の本文が commit の本文になる。マージした後、ブランチは消える
- PR は、同じ理由で同じ確認の仕方をする変更のまとまりにする。単独で確認でき、単独で戻せる形にする
- 通していない検証は、通していないと書いてよい。通したふりをされる方が困る

## Issue

- Issue は「やると決まった作業」1件。仕様と判断の正本はリポジトリのファイル（`docs/`）に置き、Issue はそこを指す
- 本文に書くのは、目的、範囲、完了の条件、先に終わる Issue（`Blocked by #N`）、正本へのリンク
- GitHub に作る前の下書きは `docs/issues/` に置く

## ライセンス

コードを持ち込むときは、元のライセンスが MIT と両立することを確かめ、`NOTICE.md` に元と著作権の表示を足す。
