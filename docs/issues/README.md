# Issue の下書き: tsshogi の移植と obs-shogi の移行

oxshogi が同じ入力に tsshogi と同じ結果を返し、USI と定跡も受け持ち、obs-shogi が棋譜のライブラリ5つ（フロントの tsshogi・json-kifu-format・shogi.js、Rust の converter・shogi_core）と、Rust 側の USI の状態機械・定跡の読み手を oxshogi に替えられるようにする。
いまは土台（取り込んだ読み書きと検証）ができた所。次の一手は OX-01（差分テストの土台）。GitHub にはまだ作っていない。

## 現在地

1. 読み書き（KIF・KI2・CSA・JKF・USI の書き出し） — 取り込み済み。JKF が中心で、木はまだ無い
2. 差分テストの土台 — 未着手（OX-01、OX-02）
3. 局面の型・木・位置・編集 — 未着手（OX-03〜06）
4. 読み書きを木に付け替える — 未着手（OX-07〜12）
5. 表記・ルール — 未着手（OX-13〜17）
6. USI — 未着手。表記は `oxshogi`（OX-10、OX-25）、メッセージと手順は `oxshogi-usi`（OX-26、OX-27）
7. 定跡 — 未着手。`oxshogi-book`（OX-28〜30）
8. WASM の包みと obs-shogi の口 — 未着手（OX-18〜24、OX-31）。置き場所は利用者が決める（OX-24）
9. obs-shogi の移行 — oxshogi の口ができてから、obs-shogi の Issue として行う（OS-1〜7）

## 一覧

区切りとの対応: 差分テストの土台＝OX-01・02、読み書き＝OX-07〜12、木と位置と編集＝OX-03〜06、表記＝OX-13、ルール＝OX-14〜17、USI の表記＝OX-10・25、USI のメッセージと手順＝OX-26・27、定跡＝OX-28〜30、WASM の包み＝OX-18〜20・24・31、obs-shogi から使うための口＝OX-21〜23。

crate の分け方（`docs/decisions.md` の判断ログ）: `oxshogi`（棋譜・ルール・USI の表記）、`oxshogi-usi`（USI のメッセージと手順）、`oxshogi-book`（定跡）、`oxshogi-wasm`（`oxshogi` だけを包む）。

| 作る順 | ID | 作る先 | 題 | 先に終わる Issue |
| --- | --- | --- | --- | --- |
| 1 | [OX-01](OX-01-differential-oracle.md) | oxshogi | tsshogi で読んだ結果を正解にし、Rust の結果と比べられる | なし |
| 2 | [OX-02](OX-02-differences-list.md) | oxshogi | tsshogi と違える所が一覧になり、一覧に無い違いで差分テストが落ちる | OX-01 |
| 3 | [OX-03](OX-03-position-types.md) | oxshogi | 局面・駒・指し手を持ち、SFEN を tsshogi と同じ綴りで読み書きできる | OX-01 |
| 4 | [OX-04](OX-04-record-tree.md) | oxshogi | 分岐を持つ棋譜を、変わらない版として持てる | OX-03 |
| 5 | [OX-05](OX-05-record-path.md) | oxshogi | 棋譜の中の位置を、読み直しても同じ所を指す並びで表し、局面を引ける | OX-04 |
| 6 | [OX-06](OX-06-record-edit.md) | oxshogi | 棋譜を、手の追加・分岐の操作・コメントなどで編集できる | OX-05 |
| 7 | [OX-07](OX-07-jkf-io.md) | oxshogi | JKF と木を行き来でき、何も失わない | OX-04、OX-01 |
| 8 | [OX-08](OX-08-kakinoki-read.md) | oxshogi | KIF と KI2 を木に読み、読み飛ばした行を報告する | OX-04、OX-02 |
| 9 | [OX-09](OX-09-csa-read.md) | oxshogi | CSA を木に読み、読み飛ばした行を報告する | OX-04、OX-02 |
| 10 | [OX-10](OX-10-usi-io.md) | oxshogi | USI の局面の文字列と指し手を、1か所で読み書きできる | OX-05 |
| 11 | [OX-11](OX-11-record-write.md) | oxshogi | 木から KIF・KI2・CSA・BOD を書き、読み戻すと同じ木になる | OX-08、OX-09 |
| 12 | [OX-12](OX-12-detect-encoding.md) | oxshogi | バイト列から文字コードと形式を判定して読める | OX-08、OX-09 |
| 13 | [OX-13](OX-13-notation.md) | oxshogi | 指し手を「同」と相対表記つきで、tsshogi と同じ文字列に書ける | OX-03、OX-01 |
| 14 | [OX-14](OX-14-legality.md) | oxshogi | 合法手・王手・詰み・二歩・打ち歩詰め・行き所のない駒を判定できる | OX-03 |
| 15 | [OX-15](OX-15-repetition.md) | oxshogi | 千日手と連続王手の千日手を、1手ごとに根から組み直さずに判定できる | OX-04、OX-14 |
| 16 | [OX-16](OX-16-impasse.md) | oxshogi | 持将棋の点数・入玉宣言・トライルール・最大手数を判定できる | OX-03、OX-14 |
| 17 | [OX-17](OX-17-inspect-position.md) | oxshogi | 規則に反した局面を作れ、どこが反しているかを一覧で返す | OX-03、OX-14 |
| 18 | [OX-19](OX-19-wasm-package.md) | oxshogi | WASM の包みをビルドでき、TS の型が Rust の型から生成される | OX-03 |
| 19 | [OX-20](OX-20-wasm-versions.md) | oxshogi | JS が版をオブジェクトとして持ち、GC で解放できる | OX-19、OX-06 |
| 20 | [OX-21](OX-21-native-api-for-obs-shogi.md) | oxshogi | obs-shogi の Rust 側が、converter から乗り換えられる口を持つ | OX-05、OX-11、OX-12 |
| 21 | [OX-24](OX-24-wasm-distribution.md) | oxshogi | WASM の包みを obs-shogi が取り込む置き場所が決まる | OX-19 |
| 22 | [OX-25](OX-25-usi-pv.md) | oxshogi | 読み筋（PV）を読み書きし、日本語の表記にできる | OX-10、OX-13 |
| 23 | [OX-22](OX-22-wasm-api-for-obs-shogi.md) | oxshogi | obs-shogi のフロントが、表示と編集を版の関数で作れる | OX-20、OX-13、OX-07、OX-25、OX-11、OX-12、OX-14、OX-16、OX-17 |
| 24 | [OX-23](OX-23-performance.md) | oxshogi | 性能と WASM の大きさ・初期化の時間を、いまの数字と比べられる | OX-22、OX-21 |
| 25 | [OX-26](OX-26-usi-messages.md) | oxshogi | エンジンとの USI のメッセージを、型で読み書きできる | OX-10 |
| 26 | [OX-27](OX-27-usi-state-machine.md) | oxshogi | エンジンとの手順を、時計と入出力を持たない状態機械で持てる | OX-26 |
| 27 | [OX-28](OX-28-book-yaneuraou-db.md) | oxshogi | やねうら王のテキスト定跡を読み書きできる | OX-03、OX-10 |
| 28 | [OX-29](OX-29-book-yaneuraou-ybb.md) | oxshogi | やねうら王の .ybb を丸読みせずに引け、書ける | OX-28 |
| 29 | [OX-18](OX-18-no-panic.md) | oxshogi | 壊れた入力を流しても panic しない | OX-07、OX-08、OX-09、OX-10、OX-19、OX-26、OX-28、OX-29 |
| 30 | [OX-30](OX-30-book-lookup.md) | oxshogi | 定跡を局面から引き、定跡が続く手順を辿れる | OX-28、OX-29 |
| 31 | [OX-31](OX-31-no-io-lint.md) | oxshogi | ライブラリがファイル・ネットワーク・プロセスに触ると検証が落ちる | なし |
| 32 | [OS-1](OS-1-obs-shogi-rust-switch.md) | obs-shogi | obs-shogi の Rust 側が、converter と shogi_core の代わりに oxshogi を使う | OX-21 |
| 33 | [OS-2](OS-2-obs-shogi-wasm-open.md) | obs-shogi | obs-shogi が WASM を読み込み、棋譜を版として開く | OX-22、OX-24 |
| 34 | [OS-3](OS-3-obs-shogi-edit-save.md) | obs-shogi | obs-shogi の編集と保存が、版の操作と Rust の書き出しになる | OS-2 |
| 35 | [OS-4](OS-4-obs-shogi-index-path.md) | obs-shogi | obs-shogi の局面検索の索引が、oxshogi の並びで位置を残す | OS-1、OX-05 |
| 36 | [OS-5](OS-5-obs-shogi-remove-old-libs.md) | obs-shogi | obs-shogi から json-kifu-format・shogi.js・tsshogi を外す | OS-3、OS-4 |
| 37 | [OS-6](OS-6-obs-shogi-usi-switch.md) | obs-shogi | obs-shogi のエンジンの手順が、oxshogi-usi の状態機械を使う | OX-27 |
| 38 | [OS-7](OS-7-obs-shogi-book-switch.md) | obs-shogi | obs-shogi の定跡を oxshogi-book で引き、SFEN の受け取りが1本になる | OX-30、OS-1 |

ID は下書きの仮の番号。表は依存の順に並べてあり、上から作れば、どの Issue も先に終わる Issue の後に作られる。作るたびに、後の下書きの本文の `Blocked by OX-nn` を GitHub の番号に置き換える。各ファイルの先頭の `blocked_by` が依存の正本。

## 利用者が決めること

- **tsshogi と違える所（OX-02）。** 2026-12-12 に tsshogi 2.3.4 と取り込んだ読み手で確かめた候補は4件: `封じ手` を tsshogi は捨てる／CSA の `$EVENT` を tsshogi は「表題」に入れる／CSA の `'` のコメントを tsshogi は `'*` のものだけ残す／読み飛ばした行をどちらも返さない。仮の答え: 落とすと保存で中身が消える `封じ手` と `'` のコメントは欠陥として違え、`$EVENT` は迷うので tsshogi に合わせる
- **書き出しの綴り（OX-11）。** 取り込んだ書き手のいまの綴りを保つか、tsshogi の `exportKIF` などに揃えるか。仮の答え: いまの綴りを保つ（obs-shogi が保存するファイルの見た目が変わらない）
- **WASM の包みの置き場所（OX-24）。** 仮の答え: 公開を決めるまでは git のタグに付けたビルド物を読む
- **テキストの定跡も丸読みせずに引くか（OX-28）。** いまの obs-shogi は全体をメモリに展開している。仮の答え: 展開する作りを移し、丸読みしない引き方は `.ybb` で受ける

- **API をどこまで tsshogi に寄せるか（`docs/requirements.md` の「決まっていないこと」）。** AI が OX-03・OX-04 で決める。仮の答え: 振る舞いと結果は tsshogi に揃え、関数の形は Rust の慣例に合わせる（変わらない版を返すなど、`docs/decisions.md` の 1 と合わない所は寄せない）

## 調べること

- `usi` crate（MIT）に依存するか、自前で書くか → OX-26 で AI が決める
- 普段扱う棋譜の大きさ → 小さいものが主なら、版を持たずに毎回 JKF を渡す作りでも足りる（`docs/decisions.md` の確認事項 1）。OX-23 で測る
- JKF と木の往復で何も失わないか → 失うなら OX-02 に入れるか直す。OX-07
- TS の型の生成に tsify の系統と ts-rs のどちらを使うか → OX-19 の試作
- Linux（WebKitGTK）で WASM が動くか → 動かなければ obs-shogi の Linux 版の配り方が変わる。OS-2

## やらないこと

- エンジンのプロセスの起動と標準入出力、探索・評価、画面と画面の文言、ファイルを開くこと、局面検索の索引（`docs/requirements.md` の「やらないこと」）
- tsshogi の USEN（URL 向けの短い棋譜）。obs-shogi が使っていない。要る人が出たら足す
- tsshogi の `Record` のイベント（`on("changePosition")` など）。版は変わらない値なので、変わったことは版の同一性で分かる

## GitHub に作るとき

外への書き込みなので、利用者の許可を取ってから行う。OX は `Rioh1118/oxshogi`、OS は `Rioh1118/obs-shogi` に作る。
main と PR のブランチを push した後に作る（古い commit の `#N` が、作った Issue に参照として付かないようにする。推測）。上の表の順に作り、作るたびに後の下書きの `Blocked by` を番号に置き換える。obs-shogi の Issue を指す所は `Rioh1118/obs-shogi#N` と書いてある。
