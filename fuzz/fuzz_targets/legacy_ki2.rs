#![no_main]

use oxshogi::legacy::Format;

// 入口ごとの流し方は、速い段（`tests/no_panic.rs`）と同じものを使う。この対象が使うのはその一部。
#[allow(dead_code)]
#[path = "../../crates/oxshogi/tests/support/entries.rs"]
mod entries;

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    entries::legacy_bytes(Format::Ki2, data);
    if let Ok(text) = std::str::from_utf8(data) {
        entries::legacy_str(Format::Ki2, text);
    }
});
