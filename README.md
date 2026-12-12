# oxshogi

Shogi game records and rules in Rust, aiming to return the same results as
[tsshogi](https://github.com/sunfish-shogi/tsshogi) for the same input.

> **Status: early development.** The readers and writers for KIF / KI2 / CSA /
> JKF work today (imported from shogi-kifu-converter). The record tree, the
> rules and the WebAssembly package are being ported from tsshogi.
> Not published to crates.io or npm.

oxshogi is an independent project. It is based on and compatible with tsshogi,
but it is not an official version of tsshogi and is not affiliated with or
endorsed by tsshogi or its author.

## Scope (planned)

- Reading and writing KIF, KI2, CSA, JKF, SFEN, BOD and USI move notation,
  including variations, comments, time spent, special moves and handicaps
- A record tree with variations, positions in it, and editing
- Traditional notation (同, 右・左・直・上・引・寄, 成・不成)
- Rules: legal moves, check, mate, repetition, impasse points, entering king
- USI: positions, moves and principal variations, the messages exchanged with
  engines, and the protocol state machine (no process or I/O handling)
- Opening books: YaneuraOu text books and `.ybb` binary books, read from a
  given reader without loading large files whole
- Native Rust and WebAssembly, with TypeScript types generated from the Rust types
  (the WebAssembly package carries records and rules only)

The requirements are in [docs/requirements.md](docs/requirements.md) (Japanese),
the format specifications in [docs/spec/](docs/spec/), and the layout of the
crates and modules in [docs/architecture.md](docs/architecture.md).

## Origins

- The readers and writers come from
  [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter) by
  Yoshihiro Sugi, through the fork
  [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi).
  The history is kept in this repository.
- The record tree, notation and rules follow
  [tsshogi](https://github.com/sunfish-shogi/tsshogi) by Kubo, Ryosuke.
- The JKF types follow [json-kifu-format](https://github.com/na2hiro/json-kifu-format) by na2hiro.

See [NOTICE.md](NOTICE.md) for the copyright notices.

## Development

```bash
bash scripts/verify.sh
```

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT. See [LICENSE](LICENSE) and [NOTICE.md](NOTICE.md).
