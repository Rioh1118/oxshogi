#![no_main]

// `crates/oxshogi/tests/no_panic.rs` と同じ関数を呼ぶ。このファイルが使うのは、その一部だけである。
#[allow(dead_code)]
#[path = "../../crates/oxshogi/tests/support/entries.rs"]
mod entries;

libfuzzer_sys::fuzz_target!(|data: &str| entries::csa_move(data));
