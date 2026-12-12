//! # oxshogi
//!
//! Shogi game records and rules. The readers and writers here come from
//! [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter) and
//! are being reworked around a record tree compatible with
//! [tsshogi](https://github.com/sunfish-shogi/tsshogi). oxshogi is not affiliated
//! with either project.
//!
//! The structs in [`jkf`] are compatible with [json-kifu-format](https://github.com/na2hiro/json-kifu-format); the parsers and converters read and write Shogi kifu (game record) through them.
//! And, it also provides conversion from `JsonKifuFormat` type to [`shogi_core`](https://crates.io/crates/shogi_core)'s `Position` type.
//!
//! ## About json-kifu-format (JKF)
//!
//! See [https://github.com/na2hiro/json-kifu-format](https://github.com/na2hiro/json-kifu-format).

// The only consumer pins this crate by git tag, so the public surface is the
// contract. An undocumented `pub` is a contract nobody can read.
#![warn(missing_docs)]
// The consumer is a Tauri command, so a panic takes the application down. Every
// input here comes from a file written by someone else, which means none of
// these may sit on a path an input can reach. Tests are exempt.
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
// The lints above only see this crate. A default method on an external trait
// brings its own body — and its `debug_assert!` — to every call site, where
// they cannot reach it. `clippy.toml` names the ones that matter.
#![deny(clippy::disallowed_methods)]

pub mod converter;
pub mod error;
mod format;
mod handicap;
pub mod jkf;
mod normalizer;
mod notation;
pub mod parser;
mod shogi_core;

pub use format::Format;

/// An alias for [`jkf::JsonKifuFormat`]
pub type JKF = jkf::JsonKifuFormat;
