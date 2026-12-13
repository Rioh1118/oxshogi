#![no_main]

// 入口ごとの流し方は、速い段（`tests/no_panic.rs`）と同じものを使う。この対象が使うのはその一部。
#[allow(dead_code)]
#[path = "../../crates/oxshogi/tests/support/entries.rs"]
mod entries;

// 指し手の並びの文字列と、読み筋の入口。毎日の fuzz の対象の一覧（`.github/workflows/fuzz.yml`）を増やさずに、
// 読み筋の読み手と書き手も流す。
libfuzzer_sys::fuzz_target!(|data: &str| {
    entries::text_moves(data);
    entries::pv(data);
});
