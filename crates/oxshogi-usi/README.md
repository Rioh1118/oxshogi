# oxshogi-usi

USI engine messages and a state machine for one engine, for shogi GUIs written
in Rust. It parses and writes the commands between a GUI and an engine, and
drives the handshake, search and shutdown of one engine as a state machine. It
never starts processes, reads or writes pipes, or keeps clocks: the caller
passes lines in and gets lines and answers out. The documentation is in
Japanese.

USI のメッセージと、エンジン1本とのやりとりの手順を扱う Rust のライブラリです。

- GUI からの命令と、エンジンからの返事の読み書き。読むときは `FromStr`、書くときは `Display` を使う
- エンジン1本とのやりとりを管理する状態機械 `UsiMachine`。名前の問い合わせ、準備、探索、探索の停止、終了を扱う

プロセス、標準入出力、時計、非同期の実行環境は使いません。エンジンが出力した行を渡すと、エンジンに書く命令と、リクエストの答えを返します。
指し手と局面の文字列は [`oxshogi`](https://crates.io/crates/oxshogi) で読みます。

## インストール

```bash
cargo add oxshogi-usi
```

## 使い方

```rust
use oxshogi_usi::{EngineCommand, GoParams, GuiCommand, UsiPosition};
use std::time::Duration;

// エンジンの標準入力に書く行を作る。
let position: UsiPosition = "startpos moves 7g7f 3c3d".parse()?;
let go = GoParams { byoyomi: Some(Duration::from_secs(1)), ..GoParams::default() };
println!("{}", GuiCommand::Position(position)); // position startpos moves 7g7f 3c3d
println!("{}", GuiCommand::Go(go)); // go byoyomi 1000

// エンジンの標準出力から届いた行を読む。
let command: EngineCommand = "bestmove 2g2f ponder 8c8d".parse()?;
```

公開している型と関数は、すべて crate のルートから使えます。例はリポジトリの `crates/oxshogi-usi/examples/` にあります。

## ライセンス

MIT ライセンスです。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にあります。
