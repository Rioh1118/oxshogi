// tsshogi の color・piece・direction・square・errors の関数と中身を、入力の組ごとに呼び、
// 結果を crates/oxshogi/data/tsshogi-calls/<モジュール>.json に書き出す。cargo test はこれを Node なしで読み、
// 同じ呼び出しを Rust で行って比べる。形と置き場の理由は docs/decisions.md の判断ログ。
//
// 入力の組は、Rust の型で表せる値の全部と、読めない文字列。駒と向きは全部を、升は盤の外を 1 列ずつ
// 広げた 13 × 13 を並べる。tsshogi の型の外の値（`PieceType` でない文字列など）は Rust の型で渡せないので並べない。
//
// 値の書き方: enum は tsshogi の文字列のまま。`Piece` は [手番, 種類]、`Square` は [筋, 段]、エラーは
// { name, message, data }。NaN などの有限でない数は { number: "NaN" }。
// 呼び出しの結果は、returns（null を含む値）、undefined（tsshogi が undefined を返した）、
// throws（投げたエラーの name と message）のどれか1つ。

import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as tsshogi from "tsshogi";

const {
  Color,
  Direction,
  Piece,
  PieceType,
  Square,
  colorToSFEN,
  directionToDeltaMap,
  directionToHDirection,
  directionToVDirection,
  directions,
  handPieceTypes,
  isPromotable,
  isValidSFENColor,
  movableDirections,
  parseSFENColor,
  pieceTypeToSFEN,
  pieceTypes,
  promotedPieceType,
  resolveMoveType,
  reverseColor,
  reverseDirection,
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
// 盤の外を 1 列ずつ広げた升。0 と 10 は隣の升、-1 と 11 は桂馬で飛ぶ先。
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
