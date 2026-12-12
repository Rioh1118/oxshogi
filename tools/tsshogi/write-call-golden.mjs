// tsshogi の color・piece・direction・square・errors・move・hand・board の関数と中身を、入力の組ごとに呼び、
// 結果を crates/oxshogi/data/tsshogi-calls/<モジュール>.json に書き出す。cargo test はこれを Node なしで読み、
// 同じ呼び出しを Rust で行って比べる。形と置き場の理由は docs/decisions.md の判断ログ。
//
// 入力の組は、Rust の型で表せる値の全部と、読めない文字列。駒と向きは全部を、升は盤の外を 2 列ずつ
// 広げた 13 × 13 を並べる。tsshogi の型の外の値（`PieceType` でない文字列など）は Rust の型で渡せないので並べない。
// 盤・持ち駒・指し手は、#1 の正解にある全部の局面と指し手を入力にする。write-golden.mjs の後に流す。
//
// 値の書き方: enum は tsshogi の文字列のまま。`Piece` は [手番, 種類]、`Square` は [筋, 段]、`Board` は盤の SFEN、
// `Hand` は駒の種類ごとの丸めない枚数、エラーは { name, message, data }。NaN などの有限でない数は { number: "NaN" }。
// 呼び出しの結果は、returns（null を含む値）、undefined（tsshogi が undefined を返した）、
// throws（投げたエラーの name と message）のどれか1つ。中身を書き換える呼び出しは、呼んだ後の値を after に足す。

import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as tsshogi from "tsshogi";

const {
  Board,
  Color,
  Direction,
  Hand,
  Move,
  Piece,
  PieceType,
  Position,
  SpecialMoveType,
  Square,
  anySpecialMove,
  areSameMoves,
  areSameSpecialMoves,
  colorToSFEN,
  directionToDeltaMap,
  directionToHDirection,
  directionToVDirection,
  directions,
  handPieceTypes,
  isPromotable,
  isKnownSpecialMove,
  isValidSFENColor,
  movableDirections,
  parseSFENColor,
  parseUSIMove,
  pieceTypeToSFEN,
  pieceTypes,
  promotedPieceType,
  resolveMoveType,
  reverseColor,
  reverseDirection,
  specialMove,
  standardPieceName,
  unpromotedPieceType,
  vectorToDirectionAndDistance,
} = tsshogi;

const here = dirname(fileURLToPath(import.meta.url));
const outputRoot = join(here, "..", "..", "crates", "oxshogi", "data", "tsshogi-calls");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

const range = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => from + i);

const colors = Object.values(Color);
const types = Object.values(PieceType);
const allDirections = Object.values(Direction);
const pieces = colors.flatMap((color) => types.map((type) => new Piece(color, type)));
const boardSquares = Square.all;
// 盤の外を 2 列ずつ広げた升。0 と 10 は隣の升、-1 と 11 は桂馬で飛ぶ先。
const widenedSquares = range(-1, 11).flatMap((rank) => range(-1, 11).map((file) => new Square(file, rank)));
const offBoardSquares = widenedSquares.filter((square) => !square.valid);

// 読めない文字列は、正しい文字列の前後や大小を崩したもの、全角、空。
// `Piece` の SFEN の表は普通のオブジェクトなので、tsshogi は "toString" などの Object.prototype の名前を
// 正しい駒と読む。その駒は手番と種類に関数を持ち、Rust の型で表せないので並べない（tsshogi と違える所の一覧 #2 の候補）。
const colorStrings = ["b", "w", "", "B", "W", "black", "white", "bw", " b", "b ", "ｂ"];
const pieceStrings = [
  ...pieces.map((piece) => piece.sfen),
  "",
  "x",
  "+",
  "++P",
  "+K",
  "+k",
  "+G",
  "+g",
  "PP",
  "P+",
  " P",
  "P ",
  "+ P",
  "Ｐ",
  "歩",
  "1",
];
const usiStrings = [
  ...boardSquares.map((square) => square.usi),
  "",
  "1",
  "a",
  "0a",
  "1j",
  "a1",
  "10a",
  "1A",
  "１a",
  "1ａ",
  "5e5f",
  "5e+",
  " 5e",
  "5 e",
  "99",
  "ii",
  "😀a",
  "5😀",
];

function encode(value) {
  if (value instanceof Board) {
    return value.sfen;
  }
  // 枚数は丸めずに書く。負の枚数も書き換えた後の値として比べる。
  if (value instanceof Hand) {
    const counts = {};
    value.forEach((type, n) => {
      counts[type] = n;
    });
    return counts;
  }
  if (value instanceof Piece) {
    return [value.color, value.type];
  }
  if (value instanceof Square) {
    return [value.file, value.rank];
  }
  if (value instanceof Error) {
    return { name: value.name, message: value.message, data: value.data };
  }
  // JSON は NaN を null と書くので、tsshogi が NaN を返したこと（盤の外の段の `Square.usi`）を書き分ける。
  if (typeof value === "number" && !Number.isFinite(value)) {
    return { number: String(value) };
  }
  if (Array.isArray(value)) {
    return value.map(encode);
  }
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([key, field]) => [key, encode(field)]));
  }
  return value;
}

function outcome(call) {
  try {
    const value = call();
    return value === undefined ? { undefined: true } : { returns: encode(value) };
  } catch (error) {
    return { throws: { name: error.name, message: error.message } };
  }
}

// 1つの呼び出し。`self` は中身を呼ぶ値で、関数と静的な中身には無い。
function entry(self, args, call) {
  return { ...(self === undefined ? {} : { this: encode(self) }), args: args.map(encode), ...outcome(call) };
}

const fn = (inputs, call) => inputs.map((input) => entry(undefined, [input], () => call(input)));
const constant = (value) => [entry(undefined, [], () => value)];
const method = (selves, call) => selves.map((self) => entry(self, [], () => call(self)));
const methodWith = (selves, inputs, call) =>
  selves.flatMap((self) => inputs.map((input) => entry(self, [input], () => call(self, input))));
// 書き換えた後の値を結果にする。写してから書き換え、並べた値を変えない。
const setter = (selves, inputs, copy, set) =>
  methodWith(selves, inputs, (self, input) => {
    const changed = copy(self);
    set(changed, input);
    return changed;
  });
const copyPiece = (piece) => new Piece(piece.color, piece.type);
const copySquare = (square) => new Square(square.file, square.rank);

// 中身を書き換える呼び出し。写してから呼び、結果に加えて、呼んだ後の値を after に書く。
const mutator = (selves, argLists, copy, call) =>
  selves.flatMap((self) =>
    argLists.map((args) => {
      const changed = copy(self);
      const result = outcome(() => call(changed, ...args));
      return { this: encode(self), args: args.map(encode), ...result, after: encode(changed) };
    }),
  );
const copyBoard = (board) => {
  const copied = new Board();
  copied.copyFrom(board);
  return copied;
};
const copyHand = (hand) => {
  const copied = new Hand();
  copied.copyFrom(hand);
  return copied;
};
const copyMove = (move) =>
  new Move(move.from, move.to, move.promote, move.color, move.pieceType, move.capturedPieceType);

// #1 の正解（write-golden.mjs が先に書く）から、題材の全部の局面の盤と持ち駒の SFEN と、全部の指し手を集める。
// 指し手の手番・駒の種類・取った駒は、1つ前の局面で tsshogi に作らせる。
const recordGoldenRoot = join(here, "..", "..", "crates", "oxshogi", "data", "tsshogi");
const listJson = (dir) =>
  readdirSync(dir, { withFileTypes: true })
    .flatMap((e) => (e.isDirectory() ? listJson(join(dir, e.name)) : [join(dir, e.name)]))
    .sort();
const recordedBoardSFENs = new Set();
const recordedHandSFENs = new Set();
const recordedUSIMoves = new Set();
const recordedMoves = new Map();
for (const path of listJson(recordGoldenRoot)) {
  const { nodes } = JSON.parse(readFileSync(path, "utf8"));
  const sfenByRoute = new Map((nodes ?? []).map((node) => [node.route.join(","), node.sfen]));
  for (const node of nodes ?? []) {
    const [board, , hand] = node.sfen.split(" ");
    recordedBoardSFENs.add(board);
    recordedHandSFENs.add(hand);
    if (node.usi === undefined) {
      continue;
    }
    recordedUSIMoves.add(node.usi);
    const before = Position.newBySFEN(sfenByRoute.get(node.route.slice(0, -1).join(",")));
    const move = before?.createMoveByUSI(node.usi);
    if (move) {
      recordedMoves.set(JSON.stringify(encode(move)), move);
    }
  }
}

const boardOf = (sfen) => {
  const board = new Board();
  board.resetBySFEN(sfen);
  return board;
};
const handOf = (counts) => {
  const hand = new Hand();
  for (const [type, n] of Object.entries(counts)) {
    hand.set(type, n);
  }
  return hand;
};
const everyNth = (values, n) => values.filter((_, i) => i % n === 0);

// 盤。SFEN の読み書きは全部の局面で、升ごとの操作は数個の盤で呼ぶ。
const emptyBoardSFEN = "9/9/9/9/9/9/9/9/9";
const boardSFENs = [...recordedBoardSFENs];
const brokenBoardSFENs = [
  "",
  "/",
  "9/9/9/9/9/9/9/9",
  "9/9/9/9/9/9/9/9/9/9",
  "9/9/9/9/9/9/9/9/8",
  "9/9/9/9/9/9/9/9/10",
  "9/9/9/9/9/9/9/9/0",
  "9/9/9/9/9/9/9/9/18",
  "9/9/9/9/9/9/9/9/18P",
  "9/9/9/9/9/9/9/9/8+",
  "9/9/9/9/9/9/9/9/8+K",
  "9/9/9/9/9/9/9/9/8+G",
  "9/9/9/9/9/9/9/9/8++P",
  "9/9/9/9/9/9/9/9/7+ P",
  "9/9/9/9/9/9/9/9/8x",
  "9/9/9/9/9/9/9/9/8Ｐ",
  "9/9/9/9/9/9/9/9/８P",
  "9/9/9/9/9/9/9/9/8😀",
  "9/9/9/9/9/9/9/9/8P ",
  "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
  "9//9/9/9/9/9/9/9/9",
];
// 玉が2つずつある盤は findKing が最初の升を返すこと、玉が1つの盤は無い玉を探すことを見る。
const twoKingsBoardSFEN = "k7k/9/9/9/9/9/9/9/K7K";
const oneKingBoardSFEN = "4k4/9/9/9/9/9/9/9/9";
const allBoardSFENs = [...boardSFENs, emptyBoardSFEN, twoKingsBoardSFEN, oneKingBoardSFEN, ...brokenBoardSFENs];
const fewBoards = [new Board(), boardOf(emptyBoardSFEN), boardOf(twoKingsBoardSFEN), boardOf(boardSFENs.at(-1))];
const sampleBoards = [...fewBoards, boardOf(oneKingBoardSFEN), ...everyNth(boardSFENs, 50).map(boardOf)];

// 持ち駒。SFEN の読み書きは全部の局面で、枚数の操作は数個の持ち駒で呼ぶ。
const handSFENs = [...recordedHandSFENs];
const brokenHandSFENs = [
  "",
  "--",
  "-P",
  "P-",
  "0P",
  "00P",
  "1P",
  "10P",
  "99P",
  "100P",
  "123P",
  "P2",
  "2",
  "K",
  "k",
  "+P",
  "xP",
  " P",
  "P ",
  "Ｐ",
  "PK",
  "R2b18p",
  "😀P",
  "2P2P",
  "pP",
];
const allHandSFENs = [...handSFENs, ...brokenHandSFENs];
const parsedHands = allHandSFENs.map((sfen) => Hand.parseSFEN(sfen)).filter((pair) => pair !== null);
const distinctHands = [
  ...new Map(
    parsedHands.flatMap(({ black, white }) => [black, white]).map((hand) => [JSON.stringify(encode(hand)), hand]),
  ).values(),
];
const negativeHand = handOf({ pawn: -1, lance: -2, knight: 0, silver: 1, gold: 2, bishop: -18, rook: 3 });
const largeHand = handOf({ pawn: 123, lance: 99, knight: 100, silver: 10, gold: 2, bishop: 1, rook: 0 });
const sampleHands = [new Hand(), negativeHand, largeHand, ...everyNth(distinctHands, 40)];
const hands = [...distinctHands, negativeHand, largeHand];

// 指し手。USI の読み書きは全部の指し手で、欄の読み書きと比べる関数は種類ごとに数個の指し手で呼ぶ。
const handmadeMoves = [
  new Move(new Square(10, 1), new Square(0, 1), false, Color.BLACK, PieceType.PAWN, null),
  new Move(new Square(5, 0), new Square(5, 10), true, Color.WHITE, PieceType.ROOK, PieceType.DRAGON),
  new Move(PieceType.KING, new Square(5, 5), false, Color.BLACK, PieceType.KING, null),
  new Move(PieceType.DRAGON, new Square(5, 5), true, Color.WHITE, PieceType.DRAGON, PieceType.PAWN),
];
const moves = [...recordedMoves.values(), ...handmadeMoves];
// 手番・打つか・成るか・取るかの組ごとと、動かす駒の種類ごとに、最初の指し手を選ぶ。
const firstOfEach = (keyOf) => [...new Map(moves.map((move) => [keyOf(move), move]).reverse()).values()];
const sampleMoves = [
  ...new Set([
    ...firstOfEach((move) => [move.color, move.from instanceof Square, move.promote, move.capturedPieceType === null].join()),
    ...firstOfEach((move) => move.pieceType),
    ...handmadeMoves,
  ]),
];
const usiMoveStrings = [
  ...recordedUSIMoves,
  "",
  "7",
  "7g",
  "7g7",
  "7g7f=",
  "7g7f++",
  "7g7f+extra",
  "7g7f😀",
  "7g 7f",
  "7g7j",
  "0a1a",
  "１a1b",
  "p*5e",
  "K*5e",
  "+P*5e",
  "X*5e",
  "P*",
  "P*5",
  "P*5j",
  "*5e",
  "P*5e+",
  "😀*5e",
  "5e5e",
];
const specialMoves = [
  ...Object.values(SpecialMoveType).map(specialMove),
  ...["", "反則", "resign", "any"].map(anySpecialMove),
];
const someMoves = [
  ...sampleMoves.slice(0, 3),
  ...sampleMoves.slice(0, 3).map(copyMove),
  ...specialMoves.slice(0, 3),
  ...specialMoves.slice(-3),
];
// 欄を1つだけ変えた指し手。equals が全部の欄を比べることを見る。
const variantsOf = (move) => [
  copyMove(move),
  new Move(
    move.from instanceof Square ? move.pieceType : new Square(5, 5),
    move.to,
    move.promote,
    move.color,
    move.pieceType,
    move.capturedPieceType,
  ),
  new Move(move.from, move.to.neighbor(1, 0), move.promote, move.color, move.pieceType, move.capturedPieceType),
  new Move(move.from, move.to, !move.promote, move.color, move.pieceType, move.capturedPieceType),
  new Move(move.from, move.to, move.promote, reverseColor(move.color), move.pieceType, move.capturedPieceType),
  new Move(
    move.from,
    move.to,
    move.promote,
    move.color,
    move.pieceType === PieceType.PAWN ? PieceType.GOLD : PieceType.PAWN,
    move.capturedPieceType,
  ),
  new Move(move.from, move.to, move.promote, move.color, move.pieceType, move.capturedPieceType ? null : PieceType.GOLD),
  null,
];

const modules = {
  errors: Object.fromEntries(
    [
      "InvalidPieceNameError",
      "InvalidTurnError",
      "InvalidMoveError",
      "InvalidMoveNumberError",
      "InvalidDestinationError",
      "PieceNotExistsError",
      "InvalidLineError",
      "InvalidHandicapError",
      "InvalidBoardError",
      "InvalidHandPieceError",
      "InvalidUSIError",
    ].map((name) => [`${name}.constructor`, fn(["", "7g7f", "先手"], (data) => new tsshogi[name](data))]),
  ),
  color: {
    reverseColor: fn(colors, reverseColor),
    colorToSFEN: fn(colors, colorToSFEN),
    isValidSFENColor: fn(colorStrings, isValidSFENColor),
    parseSFENColor: fn(colorStrings, parseSFENColor),
  },
  piece: {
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
  },
  direction: {
    reverseDirection: fn(allDirections, reverseDirection),
    directions: constant(directions),
    movableDirections: fn(pieces, movableDirections),
    resolveMoveType: pieces.flatMap((piece) =>
      allDirections.map((direction) => entry(undefined, [piece, direction], () => resolveMoveType(piece, direction))),
    ),
    directionToDeltaMap: constant(directionToDeltaMap),
    vectorToDirectionAndDistance: range(-9, 9).flatMap((y) =>
      range(-9, 9).map((x) => entry(undefined, [x, y], () => vectorToDirectionAndDistance(x, y))),
    ),
    directionToVDirection: fn(allDirections, directionToVDirection),
    directionToHDirection: fn(allDirections, directionToHDirection),
  },
  square: {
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
  },
  board: {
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
    "static Board.isValidSFEN": fn(allBoardSFENs, (sfen) => Board.isValidSFEN(sfen)),
    "Board.copyFrom": mutator(fewBoards, fewBoards.map((board) => [board]), copyBoard, (board, other) =>
      board.copyFrom(other),
    ),
  },
  hand: {
    "Hand.constructor": [entry(undefined, [], () => new Hand())],
    "Hand.counts": method(hands, (hand) => hand.counts),
    // 玉と成った駒の枚数は、一度も書いていなければ NaN になり、Rust の整数で表せないので並べない。
    "Hand.count": methodWith(sampleHands, handPieceTypes, (hand, type) => hand.count(type)),
    "Hand.set": mutator(
      sampleHands.slice(0, 3),
      types.flatMap((type) => [-1, 0, 1, 2, 18].map((n) => [type, n])),
      copyHand,
      (hand, type, n) => hand.set(type, n),
    ),
    "Hand.add": mutator(
      sampleHands,
      handPieceTypes.flatMap((type) => [-3, -1, 0, 1, 2, 10].map((n) => [type, n])),
      copyHand,
      (hand, type, n) => hand.add(type, n),
    ),
    "Hand.reduce": mutator(
      sampleHands,
      handPieceTypes.flatMap((type) => [-3, -1, 0, 1, 2, 10].map((n) => [type, n])),
      copyHand,
      (hand, type, n) => hand.reduce(type, n),
    ),
    "Hand.forEach": method(hands, (hand) => {
      const called = [];
      hand.forEach((type, n) => called.push([type, n]));
      return called;
    }),
    "Hand.sfenBlack": method(hands, (hand) => hand.sfenBlack),
    "Hand.sfenWhite": method(hands, (hand) => hand.sfenWhite),
    "Hand.formatSFEN": methodWith(hands, colors, (hand, color) => hand.formatSFEN(color)),
    "static Hand.formatSFEN": [
      ...parsedHands.map(({ black, white }) => entry(undefined, [black, white], () => Hand.formatSFEN(black, white))),
      ...sampleHands.flatMap((black) =>
        sampleHands.slice(0, 3).map((white) => entry(undefined, [black, white], () => Hand.formatSFEN(black, white))),
      ),
    ],
    "static Hand.isValidSFEN": fn(allHandSFENs, (sfen) => Hand.isValidSFEN(sfen)),
    "static Hand.parseSFEN": fn(allHandSFENs, (sfen) => Hand.parseSFEN(sfen)),
    "Hand.copyFrom": mutator(
      sampleHands.slice(0, 3),
      sampleHands.slice(0, 3).map((hand) => [hand]),
      copyHand,
      (hand, other) => hand.copyFrom(other),
    ),
  },
  move: {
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
  },
};

// 呼び出し1つを1行にする。全部を字下げすると読む行が増え、1行に詰めると差分で何が変わったかを読めない。
function formatModule(module, calls) {
  const blocks = Object.entries(calls).map(
    ([name, entries]) =>
      `    ${JSON.stringify(name)}: [\n${entries.map((e) => `      ${JSON.stringify(e)}`).join(",\n")}\n    ]`,
  );
  return (
    `{\n  "tsshogi": ${JSON.stringify(tsshogiVersion)},\n  "module": ${JSON.stringify(module)},\n` +
    `  "calls": {\n${blocks.join(",\n")}\n  }\n}\n`
  );
}

rmSync(outputRoot, { recursive: true, force: true });
mkdirSync(outputRoot, { recursive: true });
for (const [module, calls] of Object.entries(modules)) {
  writeFileSync(join(outputRoot, `${module}.json`), formatModule(module, calls));
}
