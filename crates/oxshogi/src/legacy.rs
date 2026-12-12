//! The readers and writers imported from
//! [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter),
//! built around [json-kifu-format](https://github.com/na2hiro/json-kifu-format).
//! oxshogi is not affiliated with either project.
//!
//! The structs in [`jkf`] are compatible with json-kifu-format; the parsers
//! and converters read and write Shogi kifu (game record) through them. It
//! also provides conversion from `JsonKifuFormat` to
//! [`shogi_core`](https://crates.io/crates/shogi_core)'s `Position` type.
//!
//! The format stage moves each reader and writer onto the record tree at the
//! crate root and removes it from here (`docs/architecture.md`). The modules at
//! the root do not `use` this one, so nothing new is built on JKF at the centre.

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
