// tsshogi の `square` の関数と中身の呼び出し。正解の `square.json` になる。

import { Square } from "tsshogi";
import { entry, fn, constant, method, methodWith, setter, copySquare } from "./encode.mjs";
import { range, allDirections, boardSquares, widenedSquares, offBoardSquares, usiStrings } from "./inputs.mjs";

export default {
  "Square.constructor": widenedSquares.map((square) =>
    entry(undefined, [square.file, square.rank], () => new Square(square.file, square.rank)),
  ),
  "Square.file": method(widenedSquares, (square) => square.file),
  "set Square.file": setter(boardSquares, range(-1, 11), copySquare, (square, file) => {
    square.file = file;
  }),
  "Square.rank": method(widenedSquares, (square) => square.rank),
  "set Square.rank": setter(boardSquares, range(-1, 11), copySquare, (square, rank) => {
    square.rank = rank;
  }),
  "Square.x": method(widenedSquares, (square) => square.x),
  "Square.y": method(widenedSquares, (square) => square.y),
  "Square.index": method(widenedSquares, (square) => square.index),
  "Square.opposite": method(widenedSquares, (square) => square.opposite),
  "Square.neighbor(direction)": methodWith(widenedSquares, allDirections, (square, direction) =>
    square.neighbor(direction),
  ),
  "Square.neighbor(dx, dy)": widenedSquares.flatMap((square) =>
    range(-2, 2).flatMap((dy) =>
      range(-2, 2).map((dx) => entry(square, [dx, dy], () => square.neighbor(dx, dy))),
    ),
  ),
  "Square.directionTo": [
    ...methodWith(boardSquares, boardSquares, (square, other) => square.directionTo(other)),
    ...methodWith(offBoardSquares, [new Square(5, 5)], (square, other) => square.directionTo(other)),
    ...methodWith([new Square(5, 5)], offBoardSquares, (square, other) => square.directionTo(other)),
  ],
  "Square.valid": method(widenedSquares, (square) => square.valid),
  "Square.equals": [
    ...methodWith(boardSquares, boardSquares, (square, other) => square.equals(other)),
    ...methodWith(offBoardSquares, [new Square(5, 5)], (square, other) => square.equals(other)),
    ...widenedSquares.map((square) => entry(square, [square], () => square.equals(copySquare(square)))),
    ...widenedSquares.map((square) => entry(square, [null], () => square.equals(null))),
  ],
  "static Square.newByXY": range(-2, 10).flatMap((y) =>
    range(-2, 10).map((x) => entry(undefined, [x, y], () => Square.newByXY(x, y))),
  ),
  "static Square.newByIndex": fn(range(-10, 90), (index) => Square.newByIndex(index)),
  "static Square.all": constant(Square.all),
  "Square.sfen": method(widenedSquares, (square) => square.sfen),
  "Square.usi": method(widenedSquares, (square) => square.usi),
  "static Square.parseSFENSquare": fn(usiStrings, (sfen) => Square.parseSFENSquare(sfen)),
  "static Square.newByUSI": fn(usiStrings, (usi) => Square.newByUSI(usi)),
};
