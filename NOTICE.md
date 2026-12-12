# Notices

oxshogi is released under the MIT License (see [LICENSE](LICENSE)).
It contains, or is derived from, the works below. Each is also under the MIT
License; the permission notice in [LICENSE](LICENSE) is the same text, and the
copyright notices are kept here as each project states them.

oxshogi is an independent project. It is not an official version of, and is
not affiliated with or endorsed by, any of the projects below or their authors.

| Work | Copyright notice | How oxshogi uses it |
| --- | --- | --- |
| [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter) | Copyright (c) 2022 Yoshihiro Sugi | Source code, tests and test data under `crates/oxshogi/` were imported from its fork [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi) at v0.6.1, with history |
| [json-kifu-format](https://github.com/na2hiro/json-kifu-format) | Copyright (c) 2014 na2hiro (https://github.com/na2hiro) | The JSON schema `crates/oxshogi/data/specification/json-kifu-format.schema.json` is copied from it; the `jkf` module follows its format |
| [tsshogi](https://github.com/sunfish-shogi/tsshogi) | Copyright (c) 2023 Kubo, Ryosuke | oxshogi aims to return the same results as tsshogi for the same input. Code ported from tsshogi is derived from it, and the differential tests run tsshogi as the reference |
| [shogi_core](https://github.com/rust-shogi-crates/shogi_core) | Copyright (c) 2022 Rust shogi crates | Library dependency |
| [shogi_legality_lite](https://github.com/rust-shogi-crates/shogi_legality_lite) | Copyright (c) 2022 Rust shogi crates | Library dependency |

Other dependencies are used as libraries under their own licenses, as recorded
in their packages.
