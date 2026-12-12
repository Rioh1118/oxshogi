// tsshogi の `board` の関数と中身の呼び出し。正解の `board.json` になる。

import { Board, Square } from "tsshogi";
import { entry, fn, method, methodWith, mutator, copyBoard } from "./encode.mjs";
import {
  colors,
  pieces,
  boardSquares,
  widenedSquares,
  boardOf,
  emptyBoardSFEN,
  brokenBoardSFENs,
  allBoardSFENs,
  fewBoards,
  sampleBoards,
  positionOf,
  craftedPositions,
  powerDetectionOptions,
} from "./inputs.mjs";

export default {
  "Board.constructor": [entry(undefined, [], () => new Board())],
  "Board.at": methodWith(fewBoards, widenedSquares, (board, square) => board.at(square)),
  "Board.set": mutator(
    fewBoards.slice(0, 2),
    widenedSquares.flatMap((square) => [pieces[0], pieces.at(-1)].map((piece) => [square, piece])),
    copyBoard,
    (board, square, piece) => board.set(square, piece),
  ),
  "Board.swap": mutator(
    fewBoards.slice(0, 1),
    widenedSquares.flatMap((square) => [new Square(5, 9), new Square(5, 5)].map((other) => [square, other])),
    copyBoard,
    (board, square1, square2) => board.swap(square1, square2),
  ),
  "Board.remove": mutator(
    fewBoards.slice(0, 3),
    widenedSquares.map((square) => [square]),
    copyBoard,
    (board, square) => board.remove(square),
  ),
  "Board.listNonEmptySquares": method(sampleBoards, (board) => board.listNonEmptySquares()),
  "Board.listSquaresByColor": methodWith(sampleBoards, colors, (board, color) => board.listSquaresByColor(color)),
  "Board.listSquaresByPiece": methodWith(fewBoards, pieces, (board, piece) => board.listSquaresByPiece(piece)),
  "Board.clear": mutator(fewBoards, [[]], copyBoard, (board) => board.clear()),
  "Board.sfen": method(allBoardSFENs.filter(Board.isValidSFEN).map(boardOf), (board) => board.sfen),
  "Board.resetBySFEN": [
    ...mutator([new Board()], allBoardSFENs.map((sfen) => [sfen]), copyBoard, (board, sfen) => board.resetBySFEN(sfen)),
    ...mutator(
      [boardOf(emptyBoardSFEN)],
      brokenBoardSFENs.map((sfen) => [sfen]),
      copyBoard,
      (board, sfen) => board.resetBySFEN(sfen),
    ),
  ],
  "Board.findKing": methodWith(sampleBoards, colors, (board, color) => board.findKing(color)),
  // 利きは、数個の盤と確認の分かれ道ごとに作った局面の盤で、升ごとに呼ぶ。仮に変える升は、平手と釘付けの盤でだけ選ぶ。
  "Board.hasPower": [
    ...[...fewBoards, ...craftedPositions.map((position) => position.board)].flatMap((board) =>
      [...boardSquares, new Square(0, 5), new Square(5, 0), new Square(10, 10)].flatMap((target) =>
        colors.map((color) => entry(board, [target, color, undefined], () => board.hasPower(target, color))),
      ),
    ),
    ...[fewBoards[0], positionOf("4k4/9/9/9/4r4/9/9/4G4/4K4 b - 1").board].flatMap((board) =>
      boardSquares.flatMap((target) =>
        colors.flatMap((color) =>
          powerDetectionOptions.map((option) =>
            entry(board, [target, color, option], () => board.hasPower(target, color, option)),
          ),
        ),
      ),
    ),
  ],
  "Board.isChecked": [...sampleBoards, ...craftedPositions.map((position) => position.board)].flatMap((board) =>
    colors.flatMap((color) =>
      [undefined, ...powerDetectionOptions].map((option) =>
        entry(board, [color, option], () => board.isChecked(color, option)),
      ),
    ),
  ),
  "static Board.isValidSFEN": fn(allBoardSFENs, (sfen) => Board.isValidSFEN(sfen)),
  "Board.copyFrom": mutator(fewBoards, fewBoards.map((board) => [board]), copyBoard, (board, other) =>
    board.copyFrom(other),
  ),
};
