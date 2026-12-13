// 局面の編集の呼び出し（tsshogi の position モジュールの名前なので、position.json に並べる）。
//
// 少ない局面（inputs.mjs の fewPositions）と作った局面（craftedPositions）に、持ち駒を両方に持たせた2局面を足して呼ぶ。
// 編集は局面ごとに、盤の升から（駒のある最初と最後の升・歩・玉・空いた升・番号が盤の外の升）、盤の升へ（５一・５九・
// １一・９九・同じ升・番号が盤の外の升）と両方の駒台へ、駒台の駒（両方の手番の歩・飛・玉・と）から盤の升と両方の駒台へ。
// 行き所のない駒になる編集（歩を５一へ）と二歩になる編集（歩を５五へ）は、この組に入る。駒を回す編集と、動かしてから
// 回す編集も呼ぶ。

import { Color, Piece, PieceType, Position, Square } from "tsshogi";
import { copyPosition, craftedPositions, fewPositions, positionOf } from "./inputs.mjs";
import { entry, mutator } from "./encode.mjs";

const editingPositions = [
  ...fewPositions,
  ...craftedPositions,
  positionOf("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b 2P2p 1"),
  positionOf("4k4/9/9/9/9/9/9/9/4K4 w RBGSNLPrbgsnlp 1"),
];

const boardTargets = [new Square(5, 1), new Square(5, 9), new Square(1, 1), new Square(9, 9), new Square(5, 10)];
const handPieces = [Color.BLACK, Color.WHITE].flatMap((color) =>
  [PieceType.PAWN, PieceType.ROOK, PieceType.KING, PieceType.PROM_PAWN].map((type) => new Piece(color, type)),
);
const handTargets = [new Square(5, 5), new Square(5, 1), new Square(1, 1), Color.BLACK, Color.WHITE];

function boardSources(position) {
  const nonEmpty = position.board.listNonEmptySquares();
  const find = (type) => nonEmpty.find((square) => position.board.at(square).type === type);
  const empty = Square.all.find((square) => !position.board.at(square));
  return [nonEmpty[0], nonEmpty.at(-1), find(PieceType.PAWN), find(PieceType.KING), empty, new Square(10, 1)].filter(
    (square, index, all) => square !== undefined && all.findIndex((other) => other?.equals(square)) === index,
  );
}

function editingPairs(position) {
  return [
    ...boardSources(position).flatMap((from) =>
      [...boardTargets, from, Color.BLACK, Color.WHITE].map((to) => ({ from, to })),
    ),
    ...handPieces.flatMap((from) => handTargets.map((to) => ({ from, to }))),
  ];
}

function changes(position) {
  const [first] = boardSources(position);
  const moves = editingPairs(position).map((move) => ({ move }));
  const rotates = [first, new Square(5, 5), position.board.findKing(Color.BLACK)]
    .filter((square) => square !== undefined)
    .map((rotate) => ({ rotate }));
  const both = first === undefined ? [] : [{ move: { from: first, to: new Square(5, 5) }, rotate: new Square(5, 5) }];
  return [...moves, ...rotates, ...both];
}

export default {
  "Position.isValidEditing": editingPositions.flatMap((position) =>
    editingPairs(position).map(({ from, to }) => entry(position, [from, to], () => position.isValidEditing(from, to))),
  ),
  "Position.edit": editingPositions.flatMap((position) =>
    mutator([position], changes(position).map((change) => [change]), copyPosition, (changed, change) =>
      changed.edit(change),
    ),
  ),
  "Position.setColor": mutator(fewPositions, [[Color.BLACK], [Color.WHITE]], copyPosition, (changed, color) =>
    changed.setColor(color),
  ),
};

// 作った局面が読めることを確かめる（positionOf は読めなければ null を返す）。
if (editingPositions.some((position) => !(position instanceof Position))) {
  throw new Error("編集の局面が読めない");
}
