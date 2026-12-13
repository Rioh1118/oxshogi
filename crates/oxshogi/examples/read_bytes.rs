//! バイト列から棋譜を読む。文字コードと形式は中身から判定する。
//!
//! `cargo run -p oxshogi --example read_bytes`

use oxshogi::{encode_record_text, import_record_bytes, TextEncoding};

const KIF: &str = "\
手合割：平手
先手：先手の人
後手：後手の人
手数----指手---------消費時間--
   1 ７六歩(77)   ( 0:01/00:00:01)
   2 ３四歩(33)   ( 0:02/00:00:02)
   3 ２二角成(88) ( 0:03/00:00:04)
   4 同　銀(31)   ( 0:04/00:00:06)
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // ファイルから読んだバイト列の代わりに、KIF を Shift_JIS のバイト列にして使う。
    // ファイルを開くのは呼び出し側で、oxshogi はバイト列だけを受ける。
    let bytes = encode_record_text(KIF, TextEncoding::ShiftJis)?;

    let (decoded, detected) = import_record_bytes(&bytes)?;
    println!("文字コード: {:?}", decoded.encoding);
    println!("形式: {:?}", detected.format);

    let record = &detected.imported.record;
    let metadata = record.metadata();
    for key in metadata.standard_metadata_keys() {
        println!(
            "{key:?}: {}",
            metadata.standard_metadata(key).unwrap_or_default()
        );
    }
    for node in record.iter().filter(|node| node.ply() > 0) {
        println!("{} {}", node.ply(), node.display_text());
    }

    // 途中から壊れた棋譜では、読めなかった行がここに残る。
    for skipped in &detected.imported.skipped_lines {
        println!("読み飛ばした行: {skipped:?}");
    }
    Ok(())
}
