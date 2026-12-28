#![no_main]

// `crates/oxshogi/tests/no_panic.rs` と同じ関数を呼ぶ。このファイルが使うのは、その一部だけである。
#[allow(dead_code)]
#[path = "../../crates/oxshogi/tests/support/entries.rs"]
mod entries;

// `.github/workflows/fuzz.yml` の対象を増やさないように、2つの関数を1つの対象にまとめる。
libfuzzer_sys::fuzz_target!(|data: &str| {
    entries::text_moves(data);
    entries::pv(data);
});
