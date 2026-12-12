//! # oxshogi
//!
//! Shogi game records and rules, aiming to return the same results as
//! [tsshogi](https://github.com/sunfish-shogi/tsshogi) for the same input.
//! oxshogi is not affiliated with tsshogi or its author.
//!
//! The modules at the root follow tsshogi's modules one for one; where each
//! one goes and what it may `use` is in `docs/architecture.md`. Until they
//! exist, everything that works lives in [`legacy`]: the readers and writers
//! imported from shogi-kifu-converter, which the format stage moves onto the
//! new types and then removes.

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
// they cannot reach it. `clippy.toml` names the ones that matter, and the ways
// into files, the network and processes (requirement 19).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// Tests read their fixtures from `data/`. Like the panic lints above, the
// bans are for the code an input reaches, not for the tests.
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod legacy;
