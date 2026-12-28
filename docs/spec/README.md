# docs/spec/: 形式・表記・手合割の仕様

棋譜の形式（KIF、KI2、CSA、JKF、USI / SFEN）、指し手の表記、手合割と、棋譜の扱いに影響するルールを、一次資料に基づいてまとめた仕様である。規定ごとに ID を付けている。
期待される動作が分からないときは、実装ではなくこの仕様を読む。ここに書かれていないことは、まだ調べていない。一次資料を確認せずに書き足さない。

## 取り込んだ元

このディレクトリの内容は、shogi-kifu-converter-obsshogi（以下 converter）の `research/` を、2026-12-12 に写したものである。写したのは v0.6.1（commit `8f08d0a`）の時点の内容である。
その `research/` は、2026-11-21 に作り直されている。作り直す前の内容は、`.gitignore` の対象だったため git の履歴になく、失われた。コードが参照していた ID（`R-…`）は番号を変えずに使い、意味は、コードの引用と一次資料から推定して書き直した。

- 出典にある `.claude/…` のパス（レビューの報告書、検査のプログラム、作業記録）は、現在のリポジトリにはない。`git show 8f08d0a:<パス>` で読める
- `src/…` のパスは、converter から取り込み、その後に削除した読み書きのコードを指す。ただし `lib.rs` は `crates/oxshogi/src/lib.rs` を指す。読み方は [../architecture.md](../architecture.md) の「取り込んだ読み書きを消したこと」にある。`data/…` は `crates/oxshogi/data/…` を指す
- 「consumer」は、converter の利用者だった obs-shogi を指す
- 「このクレート」は、converter を指す。R-KIF-015、R-KIF-016、R-CSA-010 では oxshogi を指す
- 規定は、converter の時点で調べた内容である。oxshogi の要件（[../requirements.md](../requirements.md)）や回帰のテストの期待値（`crates/oxshogi/data/expected/`）と矛盾する箇所は、どちらかに合わせて直す前に、Issue で決める

converter の時点の要件（R-REQ）、判断（D）、実装とのずれ（GAP）は、形式の仕様ではないため [../legacy/](../legacy/) に置いている。

## 読み方

- 用語は [../glossary.md](../glossary.md) に従う
- 規定の ID は `R-<領域>-<番号>` である。`〔…〕` は出典の節を示す。出典の抜き書きは [99-sources.md](99-sources.md) にある
- **確信度**は、次の3段階で示す
  - 高: 一次資料に書かれている内容と同じ
  - 中: 資料はあるが、解釈を含む
  - 低: 一次資料がなく、コードの引用から推定した
- 「**資料なし**」と書いた規定には、一次資料がない。コードの動作を写しただけで、正しいかどうかは確認していない
- 判断 `D<番号>` は [../legacy/decisions.md](../legacy/decisions.md)、ずれ `GAP-<番号>` は [../legacy/gaps.md](../legacy/gaps.md)、要件 `R-REQ-<番号>` は [../legacy/requirements.md](../legacy/requirements.md) にある

## ファイル

| ファイル | 内容 | ID |
| --- | --- | --- |
| [10-rules.md](10-rules.md) | 棋譜の扱いに影響するルール | R-RULE |
| [20-notation.md](20-notation.md) | 伝統形式の表記と、指し手の区別の方法 | R-NOT |
| [30-kif.md](30-kif.md) | KIF | R-KIF |
| [31-ki2.md](31-ki2.md) | KI2 | R-KI2 |
| [32-csa.md](32-csa.md) | CSA | R-CSA |
| [33-jkf.md](33-jkf.md) | JKF | R-JKF |
| [34-usi-sfen.md](34-usi-sfen.md) | USI / SFEN | R-USI |
| [40-handicap.md](40-handicap.md) | 手合割 16 種 | R-HC |
| [99-sources.md](99-sources.md) | 一次資料の抜き書きと、未定義・矛盾の一覧 | — |
| [tables/format-matrix.md](tables/format-matrix.md) | 形式ごとの往復の結果 | — |

## 使わない番号

次の番号は、コードから参照されておらず、意味を推定する材料もない。欠番とし、新しい規定にも使わない。

- **R-KIF-003**、**R-KIF-009**、**R-KIF-013**
- **R-CSA-002**、**R-CSA-003**
- **R-KI2-004**
- **R-RULE-003**、**R-RULE-004**
- **R-REQ-001**、**R-REQ-005**

表記の規定は、R-NOT-006 まで使っている。**R-NOT-007** 以降は未使用である。
