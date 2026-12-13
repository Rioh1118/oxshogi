#![no_main]

// 入口ごとの流し方は、速い段（`tests/no_panic.rs`）と同じものを使う。この対象が使うのはその一部。
#[allow(dead_code)]
#[path = "../../crates/oxshogi/tests/support/entries.rs"]
mod entries;

// USI の指し手と、棋譜の USI の文字列の入口。毎日の fuzz の対象の一覧（`.github/workflows/fuzz.yml`）を増やさずに、
// 棋譜の USI の読み手も流す。
libfuzzer_sys::fuzz_target!(|data: &str| {
    entries::usi_move(data);
    entries::usi(data);
});
