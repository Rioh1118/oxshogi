# docs/spec/: 形式・表記・手合割の仕様

将棋の棋譜の形式（KIF・KI2・CSA・JKF・USI / SFEN）、表記、手合割、ルールのうち棋譜に効く範囲を、一次資料から ID つきで書く。
挙動に迷ったら、実装ではなくここを読む。書いていないことは「まだ調べていない」。一次資料に当たらずに書き足さない。

## 取り込んだ元

このディレクトリは shogi-kifu-converter-obsshogi の `research/` を、v0.6.1（commit `8f08d0a`）の時点で写したもの（2026-12-12）。
converter の時点の 2026-11-21 に作り直した版で、その前の版は `.gitignore` されていたため失われ、git の履歴にも残っていない。コードが引く ID（`R-…`）は前の版の番号をそのまま使い、意味をコードの引用と一次資料から推定して埋め直した。

- 出典に書かれた `.claude/…` のパス（レビューの報告書、検査のプログラム、作業記録）は、この版の木には無い。git の履歴にあるので `git show 8f08d0a:<パス>` で読む
- `src/…` のパスは、converter から取り込んで消した読み書きのファイルを指す（`lib.rs` だけは `crates/oxshogi/src/lib.rs`）。読み方は [../architecture.md](../architecture.md) の「取り込んだ読み書きを消したこと」。`data/…` は `crates/oxshogi/data/…`
- 「consumer」は converter の利用者だった obs-shogi を指す
- ここの規定は converter の時点で調べたもの。oxshogi の要件（[../requirements.md](../requirements.md)）や、回帰のテストの期待値（`crates/oxshogi/data/expected/`）と食い違う所は、黙ってどちらかに寄せず Issue で決める

converter の時点の要件（R-REQ）、判断（D）、実装とのずれ（GAP）は、形式の仕様ではないので [../legacy/](../legacy/) に置いた。

## 読み方

- 用語は [../glossary.md](../glossary.md) の語で書く
- 各規定は `R-<領域>-<番号>`。末尾の `〔…〕` が出典の節。出典の全文の抜き書きは [99-sources.md](99-sources.md)
- **確信度**: 高＝一次資料の文言どおり／中＝資料はあるが解釈を含む／低＝一次資料が無く、コードの引用から推定した
- **一次資料が無い規定**は「資料なし」と書く。コードの挙動を写しただけで、正しさは確認していない
- 規定が引く判断の `D<番号>` は [../legacy/decisions.md](../legacy/decisions.md) にある。ずれの `GAP-<番号>` は [../legacy/gaps.md](../legacy/gaps.md)、要件の `R-REQ-<番号>` は [../legacy/requirements.md](../legacy/requirements.md) にある

## ファイル

- [10-rules.md](10-rules.md): 将棋のルールのうち棋譜に効く範囲。R-RULE
- [20-notation.md](20-notation.md): 伝統形式の表記と曖昧さの解き方。R-NOT
- [30-kif.md](30-kif.md): KIF。R-KIF
- [31-ki2.md](31-ki2.md): KI2。R-KI2
- [32-csa.md](32-csa.md): CSA。R-CSA
- [33-jkf.md](33-jkf.md): JKF。R-JKF
- [34-usi-sfen.md](34-usi-sfen.md): USI / SFEN。R-USI
- [40-handicap.md](40-handicap.md): 手合割 16 種。R-HC
- [99-sources.md](99-sources.md): 一次資料の抜き書き、未定義と食い違いの一覧
- [tables/format-matrix.md](tables/format-matrix.md): 形式ごとの決定表

## 番号の欠け

次の番号は、コードが引いておらず、意味を推定する材料が無い。空き番号として残し、新しい規定には使わない。

- **R-KIF-003**、**R-KIF-009**、**R-KIF-013**
- **R-CSA-002**、**R-CSA-003**
- **R-KI2-004**
- **R-RULE-003**、**R-RULE-004**
- **R-REQ-001**、**R-REQ-005**

表記の規定は R-NOT-006 まで振った。**R-NOT-007** から先は、まだ振っていない。
