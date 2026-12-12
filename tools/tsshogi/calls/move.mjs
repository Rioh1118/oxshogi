// tsshogi の `move` の関数と中身の呼び出し。正解の `move.json` になる。

import {
  Move,
  PieceType,
  SpecialMoveType,
  Square,
  anySpecialMove,
  areSameMoves,
  areSameSpecialMoves,
  isKnownSpecialMove,
  parseUSIMove,
  specialMove,
} from "tsshogi";
import { entry, fn, method, setter, copyMove } from "./encode.mjs";
import { colors, moves, sampleMoves, usiMoveStrings, specialMoves, someMoves, variantsOf } from "./inputs.mjs";

export default {
  "Move.constructor": sampleMoves.map((move) => {
    const args = [move.from, move.to, move.promote, move.color, move.pieceType, move.capturedPieceType];
    return entry(undefined, args, () => new Move(...args));
  }),
  "Move.from": method(sampleMoves, (move) => move.from),
  "set Move.from": setter(sampleMoves, [new Square(5, 5), PieceType.PAWN, PieceType.DRAGON], copyMove, (move, from) => {
    move.from = from;
  }),
  "Move.to": method(sampleMoves, (move) => move.to),
  "set Move.to": setter(sampleMoves, [new Square(1, 1), new Square(10, 1)], copyMove, (move, to) => {
    move.to = to;
  }),
  "Move.promote": method(sampleMoves, (move) => move.promote),
  "set Move.promote": setter(sampleMoves, [true, false], copyMove, (move, promote) => {
    move.promote = promote;
  }),
  "Move.color": method(sampleMoves, (move) => move.color),
  "set Move.color": setter(sampleMoves, colors, copyMove, (move, color) => {
    move.color = color;
  }),
  "Move.pieceType": method(sampleMoves, (move) => move.pieceType),
  "set Move.pieceType": setter(sampleMoves, [PieceType.PAWN, PieceType.DRAGON], copyMove, (move, type) => {
    move.pieceType = type;
  }),
  "Move.capturedPieceType": method(sampleMoves, (move) => move.capturedPieceType),
  "set Move.capturedPieceType": setter(sampleMoves, [null, PieceType.ROOK], copyMove, (move, type) => {
    move.capturedPieceType = type;
  }),
  "Move.equals": sampleMoves.flatMap((move) =>
    variantsOf(move).map((other) => entry(move, [other], () => move.equals(other))),
  ),
  "Move.withPromote": method(sampleMoves, (move) => move.withPromote()),
  "Move.usi": method(moves, (move) => move.usi),
  parseUSIMove: fn(usiMoveStrings, parseUSIMove),
  specialMove: fn(Object.values(SpecialMoveType), specialMove),
  anySpecialMove: fn(["", "反則", "resign", "any"], anySpecialMove),
  isKnownSpecialMove: fn([...specialMoves, ...sampleMoves.slice(0, 3)], isKnownSpecialMove),
  areSameSpecialMoves: specialMoves.flatMap((a) =>
    specialMoves.map((b) => entry(undefined, [a, b], () => areSameSpecialMoves(a, b))),
  ),
  areSameMoves: someMoves.flatMap((a) => someMoves.map((b) => entry(undefined, [a, b], () => areSameMoves(a, b)))),
};
