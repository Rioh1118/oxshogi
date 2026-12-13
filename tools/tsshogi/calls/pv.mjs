// 読み筋の書き方と読み方の呼び出し（#22）。正解は text.json に、text.mjs の呼び出しと並べて書く。
//
// 読み筋は、題材の棋譜の手順から作る。本譜の途中の局面から続く 12 手と、分岐の手から続く 12 手。ほかに、作った読み筋
// （途中に移動元の升に駒の無い手、確認では弾かれるが指せる手、後手から指す局面、成と不成、打、相対表記の分かれ道、空の読み筋）。
// `parsePV` は、`formatPV` が書いた全部の文字列と、作った文字列を、同じ局面から読む。

import { Color, InitialPositionSFEN, Move, PieceType, Position, Square, formatPV, parsePV } from "tsshogi";
import { entry } from "./encode.mjs";
import { readSubjects } from "../subjects.mjs";

const PV_LENGTH = 12;

// ノード `node` から `.next` を辿った、指し手だけの並び。
function movesFrom(node) {
  const moves = [];
  for (let p = node; p && moves.length < PV_LENGTH; p = p.next) {
    if (p.move instanceof Move) {
      moves.push(p.move);
    }
  }
  return moves;
}

const subjectPVs = readSubjects()
  .map(({ record }) => record)
  .filter((record) => !(record instanceof Error))
  .flatMap((record) => {
    const pvs = [];
    let ply = 0;
    for (let node = record.first; node; node = node.next, ply++) {
      if (ply % 25 === 0) {
        pvs.push({ position: Position.newBySFEN(node.sfen), pv: movesFrom(node.next) });
      }
    }
    const branches = [];
    record.forEach((node) => {
      if (node.branchIndex > 0 && branches.length < 3) {
        branches.push(node);
      }
    });
    for (const branch of branches) {
      pvs.push({ position: Position.newBySFEN(branch.prev.sfen), pv: movesFrom(branch) });
    }
    return pvs.filter(({ pv }) => pv.length > 0);
  });

const standard = new Position();
const play = (position, usis) => {
  const p = position.clone();
  return usis.map((usi) => {
    const move = p.createMoveByUSI(usi);
    p.doMove(move, { ignoreValidation: true });
    return move;
  });
};
const handicap = Position.newBySFEN(InitialPositionSFEN.HANDICAP_ROOK);
const promotion = Position.newBySFEN("4k4/9/1S1P1N1L1/9/1B5R1/9/9/9/4K4 b - 1");
const dropping = Position.newBySFEN("4k4/9/9/9/4G4/9/9/9/4K4 b GSP 1");
// 同じ升へ金が3枚動ける局面。引・寄・上が付く。
const golds = Position.newBySFEN("4k4/9/9/9/9/3GGG3/3G1G3/4G4/4K4 b - 1");
const nothingAt55 = new Move(new Square(5, 5), new Square(5, 4), false, Color.BLACK, PieceType.PAWN, null);
const craftedPVs = [
  { position: standard, pv: [] },
  { position: standard, pv: play(standard, ["7g7f", "3c3d", "8h2b+", "3a2b", "B*4e", "B*6e"]) },
  // 2手目に移動元の升に駒が無い手。その手までを書いて止める。
  { position: standard, pv: [...play(standard, ["7g7f"]), nothingAt55, ...play(standard, ["3c3d"])] },
  // 確認では弾かれるが、確認せずに指せる手（自分の駒を取る、持っていない駒を打つ）。
  { position: standard, pv: play(standard, ["5i4i", "3c3d", "P*5e"]) },
  { position: handicap, pv: play(handicap, ["3c3d", "7g7f", "2b7g+", "8h7g"]) },
  { position: promotion, pv: play(promotion, ["8c8b+"]) },
  { position: promotion, pv: play(promotion, ["8c8b"]) },
  { position: promotion, pv: play(promotion, ["4c5a+"]) },
  { position: promotion, pv: play(promotion, ["4c5a"]) },
  { position: dropping, pv: play(dropping, ["G*5d"]) },
  { position: golds, pv: play(golds, ["5f5g", "5a4a", "4f5f", "4a5a", "6g6f"]) },
  { position: dropping, pv: play(dropping, ["5e5d", "5a5b", "G*5c"]) },
];
const formatInputs = [...subjectPVs, ...craftedPVs];

const parseInputs = [
  ...formatInputs.map(({ position, pv }) => ({ position, text: formatPV(position, pv) })),
  ...[
    "",
    "▲７六歩 △３四歩",
    "７六歩",
    "▲７六歩△投了",
    "▲７六歩△３四歩▲５五歩",
    "▲７六歩△同　歩",
    "▲７六歩xyz",
  ].map((text) => ({ position: standard, text })),
];

export default {
  formatPV: formatInputs.map(({ position, pv }) => entry(undefined, [position, pv], () => formatPV(position, pv))),
  parsePV: parseInputs.map(({ position, text }) => entry(undefined, [position, text], () => parsePV(position, text))),
};
