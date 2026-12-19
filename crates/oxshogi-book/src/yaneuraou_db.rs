//! やねうら王のテキスト定跡（`#YANEURAOU-DB2016`、拡張子 `.db`）の読み手と書き手。
//!
//! 出典: やねうら王 Wiki「定跡の作成」、`source/book/book.h`。このモジュールが引くやねうら王の行番号は、すべて `v9.40`
//! 時点。読み手は obs-shogi の `src-tauri/src/book/yaneuraou_db/`（版 `8645ca30`、MIT）を移したもので、obs-shogi の読み手は
//! やねうら王の公開ソース（GPL-3.0）を読んで振る舞いを突き合わせたが、コードは写していない。書き手と、丸読みしない読み手は、
//! やねうら王 Wiki の「定跡の作成」「思考エンジンオプション」と、形式の突き合わせの表
//! （`docs/state-transitions/yaneuraou-db-parse.md`）から書いた。
//!
//! ```text
//! #YANEURAOU-DB2016 1.00
//! # NOE:2
//! sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1
//! 7g7f 3c3d 50 32 1234
//! 2g2f 8c8d -10 32 567
//! ```
//!
//! 読み手は2つある。[`read_yaneuraou_db`] はファイルの全体をメモリに展開する。並んでいないファイルや、書いた定跡を読み戻すとき、
//! 小さなファイルに使う。[`SortedYaneuraouDb`] は局面の順に並んだファイルを丸読みせず、引くたびに二分探索する。

mod dedup;
mod expand;
mod limits;
mod lines;
mod moves;
mod sorted;
mod write;

pub use expand::{read_yaneuraou_db, ExpandedBook};
pub(crate) use limits::fits_expanded;
pub use limits::{DbLimits, DEFAULT_MAX_EXPANDED_BYTES, DEFAULT_MAX_LINE_BYTES};
pub use sorted::SortedYaneuraouDb;
pub use write::write_yaneuraou_db;
