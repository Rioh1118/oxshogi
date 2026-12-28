//! 期待値のファイル（`data/expected/`）の読み書き。
//!
//! 環境変数 `OXSHOGI_UPDATE_EXPECTED=1` を指定してテストを実行すると、比べる代わりに、実際の結果で期待値を更新する。
//! 手順は `CONTRIBUTING.md` の「期待値を書き直す」を参照。

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const UPDATE_VARIABLE: &str = "OXSHOGI_UPDATE_EXPECTED";

pub(crate) fn is_updating() -> bool {
    std::env::var(UPDATE_VARIABLE).is_ok_and(|value| value == "1")
}

pub(crate) fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/expected")
        .join(relative)
}

pub(crate) fn read(relative: &str) -> Value {
    serde_json::from_slice(&fs::read(path(relative)).unwrap()).unwrap()
}

/// JSON を改行して書く深さ。これより深い値は1行に書く。
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    pub(crate) arrays: usize,
    pub(crate) objects: usize,
}

/// 期待値のファイルを更新する。
///
/// 並行して動く他のテストが途中の内容を読まないように、別のファイルに書いてから置き換える。
pub(crate) fn write(relative: &str, value: &Value, layout: Layout) {
    let path = path(relative);
    let written = path.with_extension("json.new");
    fs::write(&written, text(value, layout)).unwrap();
    fs::rename(&written, &path).unwrap();
}

pub(crate) fn text(value: &Value, layout: Layout) -> String {
    let mut out = String::new();
    format(value, 0, layout, &mut out);
    out.push('\n');
    out
}

fn format(value: &Value, depth: usize, layout: Layout, out: &mut String) {
    let indent = "  ".repeat(depth + 1);
    let close = "  ".repeat(depth);
    match value {
        Value::Array(items) if depth <= layout.arrays && !items.is_empty() => {
            out.push_str("[\n");
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&indent);
                format(item, depth + 1, layout, out);
            }
            out.push('\n');
            out.push_str(&close);
            out.push(']');
        }
        Value::Object(fields) if depth <= layout.objects && !fields.is_empty() => {
            out.push_str("{\n");
            for (at, (key, field)) in fields.iter().enumerate() {
                if at > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&indent);
                out.push_str(&serde_json::to_string(key).unwrap());
                out.push_str(": ");
                format(field, depth + 1, layout, out);
            }
            out.push('\n');
            out.push_str(&close);
            out.push('}');
        }
        _ => out.push_str(&serde_json::to_string(value).unwrap()),
    }
}
