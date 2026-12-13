#![no_main]

// 入口ごとの流し方は、速い段（`tests/no_panic.rs`）と同じものを使う。この対象が使うのはその一部。
#[allow(dead_code)]
#[path = "../../crates/oxshogi/tests/support/entries.rs"]
mod entries;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    entries::record_bytes(data);
    if let Ok(text) = std::str::from_utf8(data) {
        entries::record(text);
        entries::usen(text);
        entries::encoded_text(text);
    }
});
