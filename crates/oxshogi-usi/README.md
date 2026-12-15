# oxshogi-usi

USI engine messages and a state machine for one engine, for shogi GUIs written
in Rust. It parses and writes the commands between a GUI and an engine, and
drives the handshake, search and shutdown of one engine as a state machine. It
never starts processes, reads or writes pipes, or keeps clocks: the caller
passes lines in and gets lines and answers out. The documentation is in
Japanese.

USI のエンジンとのメッセージと、エンジン1本とのやりとりの手順を扱う Rust のライブラリ。

- GUI からの命令とエンジンからの返事の読み書き（`FromStr` と `Display`）
- エンジン1本とのやりとりの手順（名前の問い合わせ、準備、探索、止める、閉じる）を持つ状態機械 `UsiMachine`

プロセス・標準入出力・時計・非同期の実行環境に触らない。受けた行を渡すと、書く命令と答えを返す。
指し手と局面の文字列は [`oxshogi`](https://crates.io/crates/oxshogi) で読む。

## 入れ方

```bash
cargo add oxshogi-usi
```

## 使い方

```rust
use oxshogi_usi::{EngineCommand, GoParams, GuiCommand, UsiPosition};
use std::time::Duration;

// エンジンの標準入力へ書く行。
let position: UsiPosition = "startpos moves 7g7f 3c3d".parse()?;
let go = GoParams { byoyomi: Some(Duration::from_secs(1)), ..GoParams::default() };
println!("{}", GuiCommand::Position(position)); // position startpos moves 7g7f 3c3d
println!("{}", GuiCommand::Go(go)); // go byoyomi 1000

// エンジンの標準出力から届いた行。
let command: EngineCommand = "bestmove 2g2f ponder 8c8d".parse()?;
```

公開の項目は、どれも crate のルートから引く。リポジトリの `crates/oxshogi-usi/examples/` に例がある。

## ライセンス

MIT。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にある。
