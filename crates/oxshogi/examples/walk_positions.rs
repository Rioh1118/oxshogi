//! 分岐を持つ棋譜の全部の局面を、棋譜の中の位置と一緒に辿る。位置から局面を引き直す。
//!
//! `cargo run -p oxshogi --example walk_positions`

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

    // 深さ優先で、次の手を兄弟の分岐より先に辿る。手数 0 は開始局面。
    for node in record.iter() {
        // 位置は、手数と、途中で選んだ分岐の並び。保存して後で同じノードを引ける。
        // 分岐の番号は兄弟の中の順で、0 が最初の手。最初の手しか選ばない所は並びに入らない。
        let path = node.path();
        let branches: Vec<String> = path
            .selections()
            .iter()
            .map(|selection| format!("{}手目の分岐 {}", selection.ply, selection.branch_index))
            .collect();
        // `Node::position` は開始局面から指し直すので、ノードの数が多い棋譜では、
        // 今の手を動かす `RecordCursor` で局面を持ち回す方が速い。
        println!(
            "{:>2} {:<8} 分岐[{}] {}",
            path.ply(),
            node.display_text(),
            branches.join(", "),
            node.position().sfen()
        );
    }

    // 位置から局面を引き直す。
    let last = record.iter().last().ok_or("棋譜が空")?;
    let position = record.position_at(&last.path())?;
    println!("最後に辿った局面: {}", position.sfen());
    Ok(())
}
