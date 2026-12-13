import {
  Color,
  InitialPositionSFEN,
  Move,
  PieceType,
  Position,
  Square,
  formatMove,
  formatKIFMove,
  formatSpecialMove,
  fileToMultiByteChar,
  getDirectionModifier,
  handPieceTypes,
  numberToKanji,
  parseMoves,
  pieceTypeToStringForBoard,
  pieceTypeToStringForMove,
  rankToKanji,
  stringToNumber,
  stringToPieceType,
} from "tsshogi";
import { entry, fn } from "./encode.mjs";
import { colors, handmadeMoves, plays, playsAfterMoves, range, specialMoves, types } from "./inputs.mjs";
import { readSubjects } from "../subjects.mjs";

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
// 表記だけに足す局面。竜の1枚が真っ直ぐ、もう1枚が横から同じ升へ動ける形（読むときに左右で2枚残る分かれ道）、
// 成れる段から出る・成れる段へ入る駒（成・不成）の先手と後手、駒落ち（後手から指す）の全部。
const notationSFENs = [
  "4k4/9/9/9/+R8/9/9/9/4+RK3 b - 1",
  "4k4/9/9/9/9/9/9/9/+B3+BK3 b - 1",
  "4k4/9/1S1P1N1L1/9/1B5R1/9/9/9/4K4 b - 1",
  "4k4/9/9/9/1r5b1/9/1l1n1p1s1/9/4K4 w - 1",
  ...Object.values(InitialPositionSFEN).filter((sfen) => sfen.split(" ")[1] === "w"),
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

const playsOn = (sfens) =>
  sfens.map((sfen) => Position.newBySFEN(sfen)).flatMap((before) => movesOn(before).map((move) => ({ before, move })));
const craftedPlays = playsOn(craftedSFENs);
const notationPlays = playsOn(notationSFENs);

// 作った局面の手に付ける表記の指定。直前の手は、同じ升へ動いた手（「同」になる）と別の升へ動いた手。
const optionsOf = (move, index) => {
  const elsewhere = new Move(new Square(5, 5), new Square(move.to.file === 1 ? 2 : 1, 1), false, Color.BLACK, PieceType.PAWN, null);
  return [undefined, { compatible: true }, { lastMove: move }, { lastMove: elsewhere, compatible: false }][index % 4];
};

// 盤の外の升を持つ手と、局面の手番と違う手番の手。
const handmadePlays = handmadeMoves.flatMap((move) => [
  { before: new Position(), move, options: undefined },
  { before: new Position(), move, options: { lastMove: move, compatible: true } },
]);

const formatMovePlays = [
  ...playsAfterMoves.map(({ before, move, lastMove }) => ({ before, move, options: { lastMove } })),
  ...playsAfterMoves.filter((_, i) => i % 20 === 0).map(({ before, move, lastMove }) => ({ before, move, options: { lastMove, compatible: true } })),
  ...[...craftedPlays, ...notationPlays].map(({ before, move }, i) => ({ before, move, options: optionsOf(move, i) })),
  ...handmadePlays,
];

// 読む文字列。題材の全部の手を書いた文字列（formatMove と formatKIFMove）、題材の本譜の手を繋いだ文字列、
// 同じ升へ同じ駒が2枚以上動ける升へ、相対表記の語を全部の組で付けた文字列、作った文字列。
const subjectRecords = readSubjects()
  .map(({ record }) => record)
  .filter((record) => !(record instanceof Error));
const mainLineTexts = subjectRecords.flatMap((record) => {
  const nodes = [];
  for (let node = record.first.next; node && nodes.length < 60; node = node.next) {
    nodes.push(node);
  }
  const position = record.initialPosition;
  const kif = nodes
    .filter((node) => node.move instanceof Move)
    .map((node) => (node.move.color === Color.BLACK ? "▲" : "△") + formatKIFMove(node.move, { prev: node.prev.move instanceof Move ? node.prev.move : undefined }))
    .join(" ");
  return [
    { before: position, text: nodes.map((node) => node.displayText).join("") },
    { before: position, text: kif },
  ];
});

const suffixes = ["", "左", "直", "右", "上", "寄", "引", "左上", "左寄", "左引", "右上", "右寄", "右引", "直上", "行", "打"];
const suffixTexts = [...craftedSFENs, ...notationSFENs.slice(0, 2)].flatMap((sfen) => {
  const before = Position.newBySFEN(sfen);
  const targets = new Map();
  for (const { move } of playsOn([sfen])) {
    if (move.from instanceof Square && !move.promote) {
      const key = `${move.to.file},${move.to.rank},${move.pieceType}`;
      targets.set(key, [...(targets.get(key) ?? []), move]);
    }
  }
  return [...targets.values()]
    .filter((moves) => moves.length >= 2)
    .flatMap(([move]) =>
      suffixes.map((suffix) => ({
        before,
        text: fileToMultiByteChar(move.to.file) + rankToKanji(move.to.rank) + pieceTypeToStringForMove(move.pieceType) + suffix,
      })),
    );
});

const standard = new Position();
// ▲７六歩△３四歩▲２二角成の後の局面と、その▲２二角成。
const afterCapture = new Position();
for (const usi of ["7g7f", "3c3d"]) {
  afterCapture.doMove(afterCapture.createMoveByUSI(usi));
}
const bishopCapture = afterCapture.createMoveByUSI("8h2b+");
afterCapture.doMove(bishopCapture);
const craftedTexts = [
  ["", standard],
  ["▲７六歩△３四歩▲２六歩", standard],
  ["７六歩　３四歩", standard],
  ["▲７六歩 △３四歩\n▲２二角成△同　銀", standard],
  ["☗7六歩☖3四歩", standard],
  ["▼７六歩▽３四歩", standard],
  ["▲76歩", standard],
  ["▲七六歩", standard],
  ["▲７６歩", standard],
  ["▲同歩", standard],
  ["▲同歩", standard, standard.createMoveByUSI("7g7f")],
  ["▲７六歩△投了", standard],
  ["▲７六歩△詰", standard],
  ["▲７六歩△入玉勝ち", standard],
  ["▲７六歩△反則負け", standard],
  ["▲７六歩△封じ手", standard],
  ["投了", standard],
  ["▲投了", standard],
  ["😀投了", standard],
  ["▲😀投了", standard],
  ["▲７六歩xyz△３四歩", standard],
  ["▲７六金", standard],
  ["▲５五龍", standard],
  ["▲５五竜", standard],
  ["▲５五玉打", standard],
  ["▲５五と打", standard],
  ["▲７六歩打", standard],
  ["▲７六歩(77)", standard],
  ["▲７六歩(99)", standard],
  ["▲７六歩(55)", standard],
  ["▲７六歩（77）", standard],
  ["▲７六歩(7７)", standard],
  ["▲７六歩成", standard],
  ["▲７六歩不成", standard],
  ["▲１〇歩", standard],
  ["▲十六歩", standard],
  ["　\t\n▲７六歩 △３四歩﻿  \v\f\r", standard],
  ["▲７\u0085六歩", standard],
  ["▲７᠎六歩", standard],
  ["▲", standard],
  ["▲▲７六歩", standard],
  ["△", standard],
  ["△同銀", afterCapture, bishopCapture],
  ["△同　銀▲同　飛", afterCapture, bishopCapture],
  ["△同銀", afterCapture],
  ["△２二銀", afterCapture],
  ["△３四歩▲７六歩", Position.newBySFEN(InitialPositionSFEN.HANDICAP_ROOK)],
  ["▲５四金", Position.newBySFEN("4k4/9/9/9/4G4/9/9/9/4K4 b GSP 1")],
  ["▲５四金打", Position.newBySFEN("4k4/9/9/9/4G4/9/9/9/4K4 b GSP 1")],
  ["▲５六金", Position.newBySFEN("4k4/9/9/9/4G4/9/9/9/4K4 b GSP 1")],
  ["▲５五金", Position.newBySFEN("4k4/9/9/9/9/9/9/9/4K4 b G 1")],
  ["▲５五銀", Position.newBySFEN("4k4/9/9/9/9/9/9/9/4K4 b G 1")],
].map(([text, before, lastMove]) => ({ before, text, lastMove }));

const parseInputs = [
  ...formatMovePlays.slice(0, playsAfterMoves.length).map(({ before, move, options }) => ({
    before,
    text: formatMove(before, move, options),
    lastMove: options.lastMove,
  })),
  ...playsAfterMoves.filter((_, i) => i % 4 === 0).map(({ before, move, lastMove }) => ({
    before,
    text: formatKIFMove(move, { prev: lastMove }),
    lastMove,
  })),
  ...[...craftedPlays, ...notationPlays].map(({ before, move }) => ({ before, text: formatMove(before, move) })),
  ...mainLineTexts,
  ...suffixTexts,
  ...craftedTexts,
];

// 数と駒の文字の表は、表の全部の語と、表に無い文字列。`Object.prototype` の名前（`toString` など）は、tsshogi が関数を返し、
// Rust の型で表せないので並べない（DIFF-017）。
const numberStrings = [
  ..."123456789１２３４５６７８９一二三四五六七八九",
  ...["十", "十一", "十二", "十三", "十四", "十五", "十六", "十七", "十八"],
  ...["", "0", "10", "１０", "十九", "〇", "零", "一二", " 1", "1 ", "+1", "1.0", "ⅰ"],
];
const pieceStrings = [
  ...["王", "玉", "飛", "龍", "竜", "角", "馬", "金", "銀", "成銀", "全", "桂", "成桂", "圭", "香", "成香", "杏", "歩", "と"],
  ...["", "成", "成金", "成歩", "竜王", "龍馬", "歩 ", "P", "fu", "と金"],
];

export default {
  stringToNumber: fn(numberStrings, stringToNumber),
  stringToPieceType: fn(pieceStrings, stringToPieceType),
  numberToKanji: fn(range(-1, 20), numberToKanji),
  fileToMultiByteChar: fn(range(-1, 11), fileToMultiByteChar),
  rankToKanji: fn(range(-1, 20), rankToKanji),
  pieceTypeToStringForMove: fn(types, pieceTypeToStringForMove),
  pieceTypeToStringForBoard: fn(types, pieceTypeToStringForBoard),
  formatSpecialMove: specialMoves.flatMap((move) =>
    [undefined, ...colors].map((color) => entry(undefined, [move, color], () => formatSpecialMove(move, color))),
  ),
  // 題材の全部の指し手（手を指す前の局面と組）と、作った局面の手。
  getDirectionModifier: [...plays, ...craftedPlays].map(({ before, move }) =>
    entry(undefined, [move, before], () => getDirectionModifier(move, before)),
  ),
  formatMove: formatMovePlays.map(({ before, move, options }) =>
    entry(undefined, [before, move, options], () => formatMove(before, move, options)),
  ),
  parseMoves: parseInputs.map(({ before, text, lastMove }) =>
    entry(undefined, [before, text, lastMove], () => parseMoves(before, text, lastMove)),
  ),
};
