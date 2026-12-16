# Changelog

Changes in each release of the oxshogi crates and the npm package `oxshogi`.
They share one version. Written in Japanese.

oxshogi の crate と npm のパッケージ `oxshogi` の、版ごとの変更。全部が同じ版を持つ。
0.x の間は、`0.MINOR` を上げた版が壊す変更を含みうる。`0.x.PATCH` を上げた版は互換。
版ごとの節は、版を上げる PR で書く（[docs/releasing.md](docs/releasing.md)）。

## 次の版

版を上げる PR で、見出しを `## X.Y.Z（YYYY-MM-DD）` に替え、前のタグからの PR を足す。

## 0.2.3（2026-12-16）

関数を2つ足し、壊れたエンジンでメモリが伸びる所と、遅かった所を直した。今ある公開の名前、書く文字列、ノードの値、JS に返す値と例外の文言、`.d.ts` の関数の型は変えていない。

### 足したもの

- npm の `oxshogi`: USI の読み筋（手の文字列の配列）から、手ごとの表示の文字列・手番・王手かを1回で返す `formatUSIPVMoves` を足した。読めなかった手があれば `invalid` に入れる。30 手の読み筋で、`parseUSIPV` の後に手ごとに `formatMove`・`doMove`・`positionFromSFEN` を呼ぶのは 213 µs、この関数は 17 µs（Node）（#181）
- `oxshogi`: USI の手の文字列を書き先へ直に書く `Move::write_usi` を足した（#183）

### 直したもの

- `oxshogi-usi`: `isready` の返事と、値の確認の `usiok` を待つ間に届いた `info string` の文を、1つの答えにつき合計 1 MiB（公開の定数 `MAX_INFO_STRING_BYTES`）までしか溜めないようにした。超えた文は捨て、捨てた数を `Effect::Note` で1行残す。上限より少ないときは、答えの文も `Effect` の並びも今までと同じ。準備の途中に `info string` を出し続けるエンジンで、`UsiMachine` のメモリが際限なく伸びていた（#184）
- `oxshogi-book`: `.ybb` の定跡を引くのを、100 万局面の定跡で1回 13.0 µs から 5.7 µs にした（`File` を渡したとき、aarch64 macOS、release）。読み手は開いた後に約 224 KB を持つ。開いている間にファイルを書き換えたときの結果は決めない（panic はしない）（#182）
- `oxshogi-book`: やねうら王の定跡 DB を並んだまま引くのを、64 KB の `BufReader` で 79 µs から 39 µs にした（同上）。渡す読み手の勧め（`.ybb` は `File` を直に、テキストは 8 KB 以下の `BufReader`）を `new` の文書に書いた（#182）
- `oxshogi`・`oxshogi-usi`: エンジンへ送る `position` の行を書くのを 131 手で約 4 倍、読み筋 20 手の `info` の行を読むのを 1.6 倍速くした。書く文字列と読んだ値は変わらない（#183）
- npm の `oxshogi`: WASM の関数が値を返すのを約 2 倍速くした。`positionFromSFEN` は 4.9 µs から 2.4 µs、`listLegalMoves` は 18 µs から 8.4 µs（Node）。パッケージの `snippets/` に `packed.js` が増える（#185）
- npm の `oxshogi`: `.wasm` を 1,334,448 バイトから 1,036,076 バイト（22% 減）にした。WASM の中のスタックに出る関数名は番号になる（#186）
- npm の `oxshogi`: 別の棋譜を読み直すときに、使い終えた版と読んだ値の `free()` を呼べることを README に書いた（#187）

## 0.2.2（2026-12-16）

遅かった所とメモリを直した。公開の名前、書く文字列、ノードの値、JS に返す値と例外の文言は変えていない。

### 直したもの

- `oxshogi`: 見出しのキー、1つのノードのコメントの行、しおり、USI と USEN で読まなかった行の数の2乗の時間が掛かっていた所を、数に比例するようにした。キー 10 万個（約 2 MB）の JKF を読むのは 14.2 秒から 14 ms（aarch64 macOS、release）（#165）
- `oxshogi`: KIF・KI2・USI・USEN を読むのを 3〜5 倍、形式と文字コードの判定を 4〜7 倍速くした。139 手の KIF を読むのは 290 µs から 76 µs（同上）（#167）
- `oxshogi`: カーソルで1手進む費用と、読んだ棋譜のメモリを減らした。10 万手の KIF を読んだ `Record` は約 58 MB から 22 MB。手を足して消すのを繰り返したときに増えるメモリは、1回 194 バイトから 10 バイト。`RecordCursor` と `Record` の `{:?}` の出力は変わり、カーソルのものは実行ごとに違う値になる（#167、#168）
- `oxshogi-book`: やねうら王の定跡 DB で1つの局面に候補手の行が多いとき、読むのに行の数の2乗の時間が掛かっていた所を直した。1局面に 400 万行で 7.3 秒から 259 ms（#168）
- npm の `oxshogi`: 手を受ける関数（`doMove`・`formatMove`・`formatPV` など）を約 2 倍速くした。パッケージに `snippets/oxshogi-wasm-<hash>/src/plain_copy.js` が増え、`oxshogi_wasm.js` が相対のパスで読む。バンドラがこのファイルを写さないと、パッケージ全体が読めない（#169）

## 0.2.1（2026-12-14）

公開の型を1つ足し、遅かった所を直した。書く文字列・ノードの値・合法手の並びは変えていない。

### 足したもの

- `oxshogi`: 手順の合計の消費時間を、手数ごとに覚えて前の合計に足して求める `ElapsedTotals` を足した。深さ優先の順でノードを渡せば、1つのノードあたり一定の時間で済む。返す値は `Node::total_elapsed_ms` と同じ（#163）

### 直したもの

- `oxshogi`: 消費時間のある棋譜を書く所と、ノードの合計の消費時間（`Node::total_elapsed_ms`・`Node::time_text`）を、手数の2乗の時間が掛からないようにした。300 手の KIF を書くのは 1.41 ms から 0.09 ms（aarch64 macOS、release）。npm の `oxshogi` のノードの値（`node`・`nodes`・`lineThrough`、カーソルの `moves`・`movesBefore`）も同じく速くなる（#163）
- `oxshogi`: 変化の多い棋譜を読む所を、変化の1手目のたびに開始局面から指し直さないようにした。各手数に1手の変化がある 10,000 手の KIF を読むのは 532 ms から 30 ms（同上）。読み手が返す `Record` は、最後に足した手順の手数分の局面を覚えたままになる。複製すると1つに減る（#163）
- `oxshogi`: 合法手の一覧を2〜3倍速くした。並びは変わらない（#163）

## 0.2.0（2026-12-14）

公開の名前は消していないが、JKF の読み書きと、定跡を辿る・読むときに返すものが変わるので、`0.MINOR` を上げた。

### 壊す変更

- `oxshogi`: JKF の `special` の `FUSENSHO`・`FUSENPAI` を不戦勝・不戦敗として読み、不戦勝・不戦敗を同じ語で書く。どちらも JKF の標準の語ではない。これまでは名前だけの特殊な指し手として読み、書くときは不戦勝・不戦敗とその後ろ（分岐とコメント）を書かなかった。`JkfSpecial` に値は足していない（`JkfSpecial::Other` で持つ）（#155）
- `oxshogi-book`: `walk` は、玉など持ち駒にならない駒を打つ手（`K*5e`）と、鍵にできない局面へ進む手を、その線だけの `BookWalkStop::BrokenMove` で返す。これまでは `walk` 全体が `BookError::InvalidKey` で失敗し、片方の玉が無い局面では玉を打って先へ辿った（#160）
- `oxshogi-book`: `read_yaneuraou_db` は、見出しも局面の行も無く `# NOE:` だけがあるファイルを `BookError::NoPositions` で断る。これまでは `BookError::Truncated` を返した。見出しがあるファイルは今までどおり `Truncated`（#160）

### 足したもの

- `oxshogi`: JKF の読み手（`import_jkf`・`import_jkf_string`）が、手合割 `3`・`5`・`5_L`・`7_L`・`7_R` を KIF の読み手と同じ開始局面で読む。これまでは `InvalidJkfError::UnsupportedPreset` を返した。書くときは今までどおり `OTHER` と局面で書く（#155）
- `oxshogi`: 手数の欄を書かない SFEN を返す `Position::sfen_without_ply` を足した（#161）

### 直したもの

- `oxshogi`: SFEN の読み書き（`Position`・`Board`・`Hand`・`Piece` の `from_sfen`・`is_valid_sfen`・`sfen` など）を速くした。受け付ける形と出力は変わらない。持ち駒の欄で数字が長く続くと、読むのに長さの2乗の時間が掛かっていた（#161）
- `oxshogi-book`: `read_yaneuraou_db` が局面の行を鍵にする所を速くした。225 万局面の定跡で 10.2 秒から 3.0 秒（aarch64 macOS、release）（#161）

## 0.1.0（2026-12-13）

最初の版。crates.io に `oxshogi`・`oxshogi-usi`・`oxshogi-book` を、npm に `oxshogi` を出す。

- `oxshogi`: KIF・KI2・CSA・JKF・BOD・SFEN・USEN の読み書きと、文字コードと形式の判定。分岐を持つ棋譜の木と、木の上の位置、編集。伝統的な表記。合法手・王手・詰み・千日手・持将棋の点数・入玉宣言
- `oxshogi-usi`: USI のエンジンとのメッセージの読み書きと、エンジン1本との手順の状態機械。プロセスと入出力は持たない
- `oxshogi-book`: やねうら王のテキスト定跡と `.ybb` の読み書きと、形式によらず定跡を引く読み手
- npm の `oxshogi`: `oxshogi` を WebAssembly にしたもの。TypeScript の型を Rust の型から作る
- 公開の項目は、どれも crate のルートから引く。使い方の例は、リポジトリの `crates/*/examples/` にある
