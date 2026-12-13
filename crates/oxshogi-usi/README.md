# oxshogi-usi

USI engine messages and a state machine for one engine, for shogi GUIs written
in Rust. It parses and writes the commands between a GUI and an engine, and
drives the handshake, search and shutdown of one engine as a state machine. It
never starts processes, reads or writes pipes, or keeps clocks: the caller
passes lines in and gets lines and answers out. The documentation is in
Japanese.

USI のエンジンとのメッセージと、エンジン1本とのやりとりの手順を扱う Rust のライブラリ。

- GUI からの命令とエンジンからの返事の読み書き（`FromStr` と `Display`）
- エンジン1本とのやりとりの手順（名前の問い合わせ、準備、探索、止める、閉じる）を持つ状態機械 `machine::UsiMachine`

プロセス・標準入出力・時計・非同期の実行環境に触らない。受けた行を渡すと、書く命令と答えを返す。
指し手と局面の文字列は [`oxshogi`](https://crates.io/crates/oxshogi) で読む。

## ライセンス

MIT。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にある。
