//! やねうら王のテキスト定跡を読み、局面の候補手を引き、候補手の先を辿る。
//!
//! `cargo run -p oxshogi-book --example walk_book`

use oxshogi_book::{read_yaneuraou_db, walk, BookKey, BookReader, DbLimits};

// ファイルを開くのは呼び出し側で、oxshogi-book は渡された読み手から読む。
const DB: &str = "\
#YANEURAOU-DB2016 1.00
sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1
7g7f 3c3d 50 20 10
2g2f 8c8d 30 20 5
sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2
3c3d 2g2f 40 18 7
";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut book = read_yaneuraou_db(DB.as_bytes(), &DbLimits::default())?.book;

    let start: BookKey =
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1".parse()?;
    if let Some(entry) = book.find(&start)? {
        for candidate in &entry.moves {
            println!("{} 評価値 {:?}", candidate.usi_move, candidate.value);
        }
    }

    // 候補手ごとに、定跡に載っている手を辿れるところまで辿る。
    for line in walk(&mut book, &start, &["7g7f", "2g2f"])? {
        println!("{}: {} 手 ({:?})", line.usi_move, line.plies, line.stopped);
    }
    Ok(())
}
