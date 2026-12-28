//! 分岐を含む全部の局面と、その位置を順に表示する。
//!
//! 実行: `cargo run -p oxshogi --example walk_positions`

use oxshogi::import_kif;

const KIF: &str = "\
手合割：平手
手数----指手---------消費時間--
   1 ７六歩(77)
   2 ３四歩(33)
   3 ２六歩(27)+
   4 ８四歩(83)

変化：3手
   3 ６六歩(67)
   4 ８四歩(83)
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let record = import_kif(KIF)?.record;

    // 次の手を、分岐より先にたどる。手数 0 は開始局面。
    for node in record.iter() {
        // 位置は、手数と、途中で選んだ分岐で決まる。最初の分岐（番号 0）は省く。
        let path = node.path();
        let branches: Vec<String> = path
            .selections()
            .iter()
            .map(|selection| format!("{}手目の分岐 {}", selection.ply, selection.branch_index))
            .collect();
        println!(
            "{:>2} {:<8} 分岐[{}] {}",
            path.ply(),
            node.display_text(),
            branches.join(", "),
            // `Node::position` は開始局面から指し直す。長い棋譜では `RecordCursor` を使う方が速い。
            node.position().sfen()
        );
    }

    let last = record.iter().last().ok_or("棋譜が空")?;
    // 保存した位置から、同じ局面を得る。
    let position = record.position_at(&last.path())?;
    println!("最後に辿った局面: {}", position.sfen());
    Ok(())
}
