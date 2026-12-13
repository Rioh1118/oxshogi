//! 読んだ棋譜を、KIF・KI2・CSA・JKF の文字列に書く。書いた文字列を Shift_JIS のバイト列にする。
//!
//! `cargo run -p oxshogi --example write_text`

use oxshogi::{
    encode_record_text, export_csa, export_jkf_string, export_ki2, export_kif, import_csa,
    CsaExportOptions, Ki2ExportOptions, KifExportOptions, ReturnCode, TextEncoding,
};

const CSA: &str = "\
V2.2
N+先手の人
N-後手の人
PI
+
+7776FU
T1
-3334FU
T2
+8822UM
T3
%TORYO
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let imported = import_csa(CSA)?;
    let record = &imported.record;

    let kif = export_kif(record, &KifExportOptions::default());
    println!("--- KIF\n{kif}");
    let ki2 = export_ki2(record, &Ki2ExportOptions::default());
    println!("--- KI2\n{ki2}");
    let csa = export_csa(record, &CsaExportOptions::default());
    println!("--- CSA\n{csa}");
    println!("--- JKF\n{}", export_jkf_string(record));

    // Windows の他のソフトへ渡すなら、改行を CRLF にして Shift_JIS で書く。
    let options = KifExportOptions {
        return_code: ReturnCode::CrLf,
        ..KifExportOptions::default()
    };
    let bytes = encode_record_text(&export_kif(record, &options), TextEncoding::ShiftJis)?;
    println!("--- Shift_JIS の KIF は {} バイト", bytes.len());
    Ok(())
}
