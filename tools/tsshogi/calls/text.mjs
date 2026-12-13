import { Position, Square, getDirectionModifier, handPieceTypes } from "tsshogi";
import { entry } from "./encode.mjs";
import { plays } from "./inputs.mjs";

// 相対表記の分かれ道ごとの局面。同じ升へ動ける金が3枚（左・直・右と上・寄・引）、銀が2枚、馬と竜が2枚
// （横に並ぶ・縦に並ぶ）、桂が2枚、後手の同じ形、盤にある駒と同じ駒を打つ手。
const craftedSFENs = [
  "4k4/9/9/9/9/3GGG3/3G1G3/4G4/4K4 b - 1",
  "4k4/9/9/9/9/9/3S1S3/9/4K4 b - 1",
  "4k4/9/9/9/9/9/9/1+B5+B1/4K4 b - 1",
  "4k4/9/9/1+B7/9/9/9/7+B1/4K4 b - 1",
  "4k4/9/+R7+R/9/9/9/9/9/4K4 b - 1",
  "4k4/+R8/9/9/9/9/9/9/+R3K4 b - 1",
  "4k4/9/9/9/9/9/9/9/2N1N1K2 b - 1",
  "4k4/4g4/3g1g3/3ggg3/9/9/9/9/4K4 w - 1",
  "4k4/9/9/9/9/9/9/1+b5+b1/4K4 w - 1",
  "4k4/9/9/9/4G4/9/9/9/4K4 b GSP 1",
  "4k4/9/9/9/9/9/9/9/4K4 b G 1",
];

// 手番の側の駒から利いている升への手（成る手も）と、持ち駒を全部の升へ打つ手。
function movesOn(position) {
  const moves = [];
  for (const to of Square.all) {
    for (const from of position.listAttackers(to)) {
      if (position.board.at(from).color === position.color) {
        const move = position.createMove(from, to);
        moves.push(move, move.withPromote());
      }
    }
  }
  for (const type of handPieceTypes) {
    if (position.hand(position.color).count(type) > 0) {
      for (const to of Square.all) {
        moves.push(position.createMove(type, to));
      }
    }
  }
  return moves;
}

const craftedPlays = craftedSFENs
  .map((sfen) => Position.newBySFEN(sfen))
  .flatMap((before) => movesOn(before).map((move) => ({ before, move })));

// 題材の全部の指し手（手を指す前の局面と組）と、作った局面の手。
export default {
  getDirectionModifier: [...plays, ...craftedPlays].map(({ before, move }) =>
    entry(undefined, [move, before], () => getDirectionModifier(move, before)),
  ),
};
