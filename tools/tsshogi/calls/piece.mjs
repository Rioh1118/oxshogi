// tsshogi の `piece` の関数と中身の呼び出し。正解の `piece.json` になる。

import {
  Piece,
  handPieceTypes,
  isPromotable,
  pieceTypeToSFEN,
  pieceTypes,
  promotedPieceType,
  standardPieceName,
  unpromotedPieceType,
} from "tsshogi";
import { entry, fn, constant, method, methodWith, setter, copyPiece } from "./encode.mjs";
import { colors, types, pieces, pieceStrings } from "./inputs.mjs";

export default {
  standardPieceName: fn(types, standardPieceName),
  pieceTypes: constant(pieceTypes),
  handPieceTypes: constant(handPieceTypes),
  isPromotable: fn(types, isPromotable),
  promotedPieceType: fn(types, promotedPieceType),
  unpromotedPieceType: fn(types, unpromotedPieceType),
  pieceTypeToSFEN: fn(types, pieceTypeToSFEN),
  "Piece.constructor": colors.flatMap((color) =>
    types.map((type) => entry(undefined, [color, type], () => new Piece(color, type))),
  ),
  "Piece.color": method(pieces, (piece) => piece.color),
  "set Piece.color": setter(pieces, colors, copyPiece, (piece, color) => {
    piece.color = color;
  }),
  "Piece.type": method(pieces, (piece) => piece.type),
  "set Piece.type": setter(pieces, types, copyPiece, (piece, type) => {
    piece.type = type;
  }),
  "Piece.black": method(pieces, (piece) => piece.black()),
  "Piece.white": method(pieces, (piece) => piece.white()),
  "Piece.withColor": methodWith(pieces, colors, (piece, color) => piece.withColor(color)),
  "Piece.equals": methodWith(pieces, pieces, (piece, other) => piece.equals(other)),
  "Piece.promoted": method(pieces, (piece) => piece.promoted()),
  "Piece.unpromoted": method(pieces, (piece) => piece.unpromoted()),
  "Piece.isPromotable": method(pieces, (piece) => piece.isPromotable()),
  "Piece.rotate": method(pieces, (piece) => piece.rotate()),
  "Piece.id": method(pieces, (piece) => piece.id),
  "Piece.sfen": method(pieces, (piece) => piece.sfen),
  "static Piece.isValidSFEN": fn(pieceStrings, (sfen) => Piece.isValidSFEN(sfen)),
  "static Piece.newBySFEN": fn(pieceStrings, (sfen) => Piece.newBySFEN(sfen)),
};
