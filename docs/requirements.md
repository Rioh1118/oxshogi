# oxshogi の要件

この文書が oxshogi の要件の正本。設計の判断は [decisions.md](decisions.md)、構成は [architecture.md](architecture.md) にある。

要件の多くは、最初の利用者であるデスクトップアプリ obs-shogi（`Rioh1118/obs-shogi`）の必要から来ている。2026-12-12 に obs-shogi の計画（`.claude/plans/shogi-core/requirements.md`、USI と定跡を足した版）から写し、その後はここが正本。
由来として引くパスと Issue の番号は、断りが無ければ obs-shogi のもの。obs-shogi がどう乗り換えるかは、obs-shogi の Issue で扱う。

## 何を作るか

将棋の棋譜とルールを扱う Rust のライブラリを、公開の OSS として作る。名前は `oxshogi`（リポジトリ `Rioh1118/oxshogi`、crate `oxshogi`）。
tsshogi（TypeScript の将棋ライブラリ）と同じ範囲を Rust で受け持ち、そこに USI と定跡を足す。
ネイティブ（Rust から直接）と WASM（JS から）の両方から使える。

受け持つもの:

- 棋譜の読み書き、分岐を持つ棋譜の木、木の上の位置、編集
- 表記（「同」・相対表記・読み筋）
- ルール（合法手・千日手・持将棋など）
- USI（表記、エンジンとのメッセージと手順。プロセスは持たない）
- 定跡（やねうら王の定跡ファイルの読み書き）

**利用者のアプリにいまあるロジックでも、将棋のライブラリとして一般に要るものは入れる。** 例は obs-shogi のフロントにある「同」と相対表記、分岐の編集、手順の上の位置。
入れるかどうかは「将棋のライブラリを使う人が一般に要るか」で決め、1つのアプリだけの都合（画面の文言、保存の段取り）は入れない。
obs-shogi はフロントにロジックを残さないことを目標にしているが、一律の規則にはせず、1つずつ判断する。

構造・型名・ファイル名は、ライブラリの側で決める。この文書の語（Record、版など）は仮の呼び名。

## 由来: obs-shogi で実装が二重になっていること

obs-shogi では、同じ責務を持つライブラリが、フロントに3つ（tsshogi、json-kifu-format、shogi.js）、Rust に2つ（shogi-kifu-converter の fork、shogi_core）ある。
フロントで3つのどれかを読むファイルは、テスト以外で 55（2026-12-12 に main で数えた）。

二重になっていることで、文書と Issue に残っている問題:

- **開く（tsshogi）と保存する（converter）が別の実装で、往復で中身が変わる。** CSA の `$EVENT` が消える、`'` だけの行が落ちる（`docs/spec/features/kifu-metadata.md`、`docs/spec/screens/kifu-stream.md`）
- **画面では開けるのに、局面検索の索引だけが読めない棋譜がある。** 索引の側は画面の断り方を真似ている（`docs/state-transitions/search.md` の 213 行目付近、`src-tauri/src/search/read/csa.rs` の `viewer_refuses`）
- **空の変化の分岐の番号の付け方が、Rust の索引と TS で違う**（#199）
- **SFEN を受け取る実装が Rust に2本ある**（#236。局面検索と定跡）
- **合法手の判定がフロントに2つある**（#536。対局の画面がまだ無いので、利用者はいま踏めない）
- **USI の指し手の読み書きが3か所にある。** フロントの `src/entities/game/lib/usiMove.ts`、tsshogi（読み筋の表示 `src/shared/lib/shogi/moveText.ts`）、Rust の `src-tauri/src/book/usi_move.rs`
- **再生器の落とし穴。** 要求した局面に届かなければ黙って止まり、無い変化を黙って捨てる（`CLAUDE.md`「既知の落とし穴」）
- **json-kifu-format はアーカイブ済み**（`docs/rules/vocabulary.md` 61 行目）。棋譜の木と再生の土台を、もう誰も直さない

oxshogi が実装を1つにすれば、これらは作りの上で起きなくなる。要件の多くは、これらを起こさないためにある。

## 要件

### 形式と互換

1. **読み書きする形式:** KIF / KI2 / CSA / JKF / SFEN / BOD / USI。分岐、コメント、消費時間、特殊な手（投了・中断・千日手など）、駒落ち、しおり（tsshogi の `bookmark`）、文字コードの判定（いまの `src-tauri/crates/kifu-text`）を含む
2. **読みの結果が tsshogi と一致する。** 同じ入力を両方で読み、JKF に書き出して比べる差分テストで守る。違える所は一覧で持ち、1件ごとにテストを置く。違えるのは tsshogi の挙動が欠陥と言える所だけで、迷ったら tsshogi に合わせる
3. **読み飛ばした行を報告する。** tsshogi はこれを返さないので、取り込みの画面で途中から壊れた棋譜を見分けられない（`docs/spec/screens/create-file.md`）
4. **読んで書いたら同じものに戻る。** 開いて保存しただけで中身が変わらない

### 棋譜の木・位置・編集

5. **木と位置。** 位置は「手数」と「どの分岐を選んだか」の並びで表す。要求した位置に着いたかを戻り値で返す。棋譜を読み直しても同じ所を指す（索引がキャッシュに位置を残している: `src-tauri/src/search/types.rs`）。分岐の番号の付け方は1つ（#199）
6. **編集:** 手を足す（あれば進むだけ、無ければ分岐を作る）、分岐を消す・本譜にする・並べ替える、コメント、消費時間、見出し。いま `src/entities/kifu/lib/`（`applyMoveWithBranch.ts`、`branchEdit.ts` など）が持つ振る舞い
7. **版は変わらない値。** 編集は前の版を書き換えず新しい版を返し、変えていない部分は前の版と共有する。複製は安い。そのうえで `goto` / `append` のような書き味を持たせてよい（[decisions.md](decisions.md) の 1）
8. **いまの位置以外も引ける。** 「版と位置を渡して局面を返す」問い合わせを持つ。棋譜一覧のために、1本の手順の全行をまとめて返す問い合わせも持つ（行ごとに呼ぶと手数の2乗になる）

### 表記とルール

9. **表記:** 「同」、相対表記（右・左・直・上・引・寄）、成・不成。tsshogi の `formatKIFMove` と同じ文字列を返す
10. **ルール:** 合法手、王手、詰み、二歩、打ち歩詰め、行き所のない駒、千日手、連続王手の千日手、持将棋の点数、入玉宣言、トライルール、最大手数。対局の間は判定を持ち回り、1手ごとに根から組み直さない。合法手は shogi_legality_lite（MIT）を使ってよい
11. **規則に反した局面を持てる。** 局面の編集は、行き所のない駒や王手放置の局面をいったん作らせ、断りの一覧を見せる（`src/entities/position/lib/inspectPosition.ts`）。局面の型はそれを受け、検査は理由の一覧で返す

### USI

12. **USI の表記:** 局面の文字列（`position sfen … moves …`）、指し手、読み筋（PV）を読み書きし、読み筋を日本語の表記にする。tsshogi の `Record.newByUSI` / `getUSI`、`parsePV` / `formatPV` の範囲。USI の指し手の読み書きは、ここ1か所にする
13. **USI のメッセージと手順:** エンジンとの間のメッセージ（`usi`、`id`、`option`、`info`、`bestmove` など）の読み書きと、手順の状態機械を持つ。**プロセスの起動と標準入出力は持たない。** いまの obs-shogi は `usi` crate（0.6.2）と自前の状態機械（`src-tauri/src/engine/usi_machine.rs`、`src-tauri/src/engine/protocol/`）で受け持っている

### 定跡

14. **やねうら王の定跡ファイルを読み書きする。** テキストの形式と、バイナリの `.ybb`。大きなファイルを丸読みせずに引ける。いまの obs-shogi は `src-tauri/src/book/`（`yaneuraou_db/`、`yaneuraou_ybb.rs`）で読んでいる
15. **出典を引き継ぐ。** `.ybb` の読み手は、やねうら王の公開ソース（GPL-3.0）を読んで書いたもので、コードは写していないと記録されている（`src-tauri/src/book/yaneuraou_ybb.rs` の冒頭）。MIT のライブラリへ移すときも、この記録を残す

### 利用者との境界

16. **SFEN の文字列を変えない。** obs-shogi は、研究局面の保存、定跡の引き当て、エンジンへの送信が SFEN の文字列で突き合わせている。手数の書き方も含めていまと同じにする。受け取る実装は1本（#236）
17. **panic しない。** WASM の panic はインスタンスごと止まり、以後の呼び出しが全部失敗する。壊れた入力でも `Result` で返す。obs-shogi のフロントは「投げたら catch して読めない棋譜として扱う」で動いている（`src/entities/game/model/provider.tsx` 335〜339 行目）
18. **WASM のパッケージ:** wasm-bindgen で包んで、TS の型を Rust の型から生成して同梱する（[decisions.md](decisions.md) の 3）。版は JS のオブジェクトとして渡し、解放は JS の GC に任せる。テスト（vitest）から同期で初期化できる関数を持つ
19. **ファイルとネットワークに触らない。** 読み書きは文字列か、渡された読み手（`Read` / `Seek`）に対して行う。ネイティブと WASM の両方のビルドを CI で回す
20. **WASM に載せる範囲を選べる。** 棋譜とルールの部分を、USI のメッセージと手順・定跡から分け、フロントが要らないものを WASM に載せずに済むようにする（crate を分けるか、機能のフラグで切るかは任せる）

### 性能

obs-shogi のいまの数字（実測）:

- 手順を1手送る（JKF から再生器を根から作り直す）: 本譜 300 手・変化 1500 本（JKF で 1.1MB）でも 0.2ms 以下
- 編集のたびの JKF 全体の複製（`structuredClone`）: 1.1MB で 12ms、22KB で 0.25ms
- tsshogi で KIF を読む: 1KB あたり約 0.47ms（`docs/IDEAS.md`）

求めること:

- 編集の費用が、棋譜全体の複製より小さい（要件 7 の共有で）
- 保存のための書き出し（版から KIF などの文字列へ）が、いまの JSON 化と送信より軽い
- 1手送りが、いまの 0.2ms と同じ桁に収まる
- WASM のビルド物の大きさと初期化の時間を測り、obs-shogi の起動を目に見えて遅くしない

## やらないこと

- エンジンのプロセスの起動と標準入出力、探索・評価
- 画面と、画面の文言
- ファイルを開くこと、局面検索の索引
- 利用者のアプリの乗り換え（obs-shogi の分は、ライブラリができてから obs-shogi の Issue で扱う）

## 決まっていないこと

- API をどこまで tsshogi に寄せるか
- WASM のパッケージの置き場所（npm の公開、GitHub Packages、git の依存）
- 普段扱う棋譜の大きさ。小さいものが主なら、版を持たずに毎回 JKF を渡す単純な作りでも足りる見込み（推測、[decisions.md](decisions.md) の確認事項 1）
- CSA の `$EVENT` を棋戦として読むのが、tsshogi の欠陥か好みか
- Linux（WebKitGTK）で WASM が動くか（未確認。obs-shogi の Linux 版が使う）

名前と、USI と定跡を範囲に入れた判断は [decisions.md](decisions.md) の「名前と範囲を決めたこと」にある。
