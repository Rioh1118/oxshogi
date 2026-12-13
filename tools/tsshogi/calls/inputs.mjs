// 正解を作る呼び出しに渡す入力の組。どのモジュールの表からも使う。
//
// 入力の組は、Rust の型で表せる値の全部と、読めない文字列。駒と向きは全部を、升は盤の外を 2 列ずつ
// 広げた 13 × 13 を並べる。tsshogi の型の外の値（`PieceType` でない文字列など）は Rust の型で渡せないので並べない。
// 盤・持ち駒・指し手・局面は、#1 の正解にある全部の局面と指し手を入力にする。write-golden.mjs の後に流す。

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  Board,
  Color,
  Direction,
  Hand,
  InitialPositionSFEN,
  Move,
  Piece,
  PieceType,
  Position,
  SpecialMoveType,
  Square,
  anySpecialMove,
  handPieceTypes,
  reverseColor,
  specialMove,
  vectorToDirectionAndDistance,
} from "tsshogi";
import { encode, copyMove } from "./encode.mjs";

const here = dirname(fileURLToPath(import.meta.url));

export const range = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => from + i);

export const colors = Object.values(Color);
export const types = Object.values(PieceType);
export const allDirections = Object.values(Direction);
export const pieces = colors.flatMap((color) => types.map((type) => new Piece(color, type)));
export const boardSquares = Square.all;
// 盤の外を 2 列ずつ広げた升。0 と 10 は隣の升、-1 と 11 は桂馬で飛ぶ先。
export const widenedSquares = range(-1, 11).flatMap((rank) => range(-1, 11).map((file) => new Square(file, rank)));
export const offBoardSquares = widenedSquares.filter((square) => !square.valid);

// 読めない文字列は、正しい文字列の前後や大小を崩したもの、全角、空。
// `Piece` の SFEN の表は普通のオブジェクトなので、tsshogi は "toString" などの Object.prototype の名前を
// 正しい駒と読む。その駒は手番と種類に関数を持ち、Rust の型で表せないので並べない（DIFF-002）。
export const colorStrings = ["b", "w", "", "B", "W", "black", "white", "bw", " b", "b ", "ｂ"];
export const pieceStrings = [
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
export const usiStrings = [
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

// #1 の正解（write-golden.mjs が先に書く）から、題材の全部の局面の盤と持ち駒の SFEN と、全部の指し手を集める。
// 指し手の手番・駒の種類・取った駒は、1つ前の局面で tsshogi に作らせる。
const recordGoldenRoot = join(here, "..", "..", "..", "crates", "oxshogi", "data", "tsshogi");
const listJson = (dir) =>
  readdirSync(dir, { withFileTypes: true })
    .flatMap((e) => (e.isDirectory() ? listJson(join(dir, e.name)) : [join(dir, e.name)]))
    .sort();
const recordedBoardSFENs = new Set();
const recordedHandSFENs = new Set();
const recordedUSIMoves = new Set();
const recordedMoves = new Map();
// 局面は手数の欄を 1 にした SFEN で集め、同じ局面を1つにする。指し手は1つ前の局面と USI の組で集める。
const recordedPositionSFENs = new Set();
const recordedPlays = new Map();
// 指し手は、1つ前の局面と、1つ前のノードの手（指し手のときだけ）との組でも集める。表記の「同」がその手を見る。
const recordedPlaysAfterMoves = new Map();
for (const path of listJson(recordGoldenRoot)) {
  const { nodes } = JSON.parse(readFileSync(path, "utf8"));
  const sfenByRoute = new Map((nodes ?? []).map((node) => [node.route.join(","), node.sfen]));
  const usiByRoute = new Map((nodes ?? []).map((node) => [node.route.join(","), node.usi]));
  for (const node of nodes ?? []) {
    const [board, , hand] = node.sfen.split(" ");
    recordedBoardSFENs.add(board);
    recordedHandSFENs.add(hand);
    recordedPositionSFENs.add(Position.newBySFEN(node.sfen).sfen);
    if (node.usi === undefined) {
      continue;
    }
    recordedUSIMoves.add(node.usi);
    const before = Position.newBySFEN(sfenByRoute.get(node.route.slice(0, -1).join(",")));
    const move = before?.createMoveByUSI(node.usi);
    if (move) {
      recordedMoves.set(JSON.stringify(encode(move)), move);
      recordedPlays.set(`${before.sfen}|${node.usi}`, { sfen: before.sfen, usi: node.usi });
      const lastUSI = usiByRoute.get(node.route.slice(0, -1).join(","));
      const lastSFEN = sfenByRoute.get(node.route.slice(0, -2).join(","));
      recordedPlaysAfterMoves.set(`${before.sfen}|${node.usi}|${lastUSI ?? ""}`, {
        sfen: before.sfen,
        usi: node.usi,
        lastSFEN: lastUSI === undefined ? undefined : lastSFEN,
        lastUSI,
      });
    }
  }
}

export const boardOf = (sfen) => {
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
export const emptyBoardSFEN = "9/9/9/9/9/9/9/9/9";
const boardSFENs = [...recordedBoardSFENs];
export const brokenBoardSFENs = [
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
export const allBoardSFENs = [...boardSFENs, emptyBoardSFEN, twoKingsBoardSFEN, oneKingBoardSFEN, ...brokenBoardSFENs];
export const fewBoards = [new Board(), boardOf(emptyBoardSFEN), boardOf(twoKingsBoardSFEN), boardOf(boardSFENs.at(-1))];
export const sampleBoards = [...fewBoards, boardOf(oneKingBoardSFEN), ...everyNth(boardSFENs, 50).map(boardOf)];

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
export const allHandSFENs = [...handSFENs, ...brokenHandSFENs];
export const parsedHands = allHandSFENs.map((sfen) => Hand.parseSFEN(sfen)).filter((pair) => pair !== null);
const distinctHands = [
  ...new Map(
    parsedHands.flatMap(({ black, white }) => [black, white]).map((hand) => [JSON.stringify(encode(hand)), hand]),
  ).values(),
];
const negativeHand = handOf({ pawn: -1, lance: -2, knight: 0, silver: 1, gold: 2, bishop: -18, rook: 3 });
const largeHand = handOf({ pawn: 123, lance: 99, knight: 100, silver: 10, gold: 2, bishop: 1, rook: 0 });
export const sampleHands = [new Hand(), negativeHand, largeHand, ...everyNth(distinctHands, 40)];
export const hands = [...distinctHands, negativeHand, largeHand];

// 指し手。USI の読み書きは全部の指し手で、欄の読み書きと比べる関数は種類ごとに数個の指し手で呼ぶ。
export const handmadeMoves = [
  new Move(new Square(10, 1), new Square(0, 1), false, Color.BLACK, PieceType.PAWN, null),
  new Move(new Square(5, 0), new Square(5, 10), true, Color.WHITE, PieceType.ROOK, PieceType.DRAGON),
  new Move(PieceType.KING, new Square(5, 5), false, Color.BLACK, PieceType.KING, null),
  new Move(PieceType.DRAGON, new Square(5, 5), true, Color.WHITE, PieceType.DRAGON, PieceType.PAWN),
];
export const moves = [...recordedMoves.values(), ...handmadeMoves];
// 手番・打つか・成るか・取るかの組ごとと、動かす駒の種類ごとに、最初の指し手を選ぶ。
const firstOfEach = (keyOf) => [...new Map(moves.map((move) => [keyOf(move), move]).reverse()).values()];
export const sampleMoves = [
  ...new Set([
    ...firstOfEach((move) => [move.color, move.from instanceof Square, move.promote, move.capturedPieceType === null].join()),
    ...firstOfEach((move) => move.pieceType),
    ...handmadeMoves,
  ]),
];
export const usiMoveStrings = [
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
export const specialMoves = [
  ...Object.values(SpecialMoveType).map(specialMove),
  ...["", "反則", "resign", "any"].map(anySpecialMove),
];
export const someMoves = [
  ...sampleMoves.slice(0, 3),
  ...sampleMoves.slice(0, 3).map(copyMove),
  ...specialMoves.slice(0, 3),
  ...specialMoves.slice(-3),
];
// 欄を1つだけ変えた指し手。equals が全部の欄を比べることを見る。
export const variantsOf = (move) => [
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

// 局面。SFEN の読み書きと王手は全部の局面で、指す・戻すは題材の全部の指し手で呼ぶ。
// 合法かの確認は、題材の指し手と、その欄を1つずつ崩した指し手と、確認の分かれ道ごとに作った局面の候補の手で呼ぶ。
export const positionOf = (sfen) => Position.newBySFEN(sfen);
export const copyPosition = (position) => position.clone();
const recordedPositions = [...recordedPositionSFENs].map(positionOf);
const handicapPositions = Object.values(InitialPositionSFEN).map(positionOf);
// 確認の分かれ道ごとの局面。打ち歩詰め（先手と後手）、逃げられる・取れる打ち歩、打った歩が角の利きを遮って逃げ道ができる打ち歩、
// 歩を取れる駒が釘付けの打ち歩詰め、釘付け、二歩、行き所のない駒（先手と後手）、成れる段と成れない駒、王手を受ける局面、
// 飛び駒の筋の駒、成った駒、玉を取る手、玉の無い局面と隣り合う玉（規則に反した局面）。
const craftedPositionSFENs = [
  "7lk/7p1/8G/9/9/9/9/9/4K4 b P 1",
  "4k4/9/9/9/9/9/g8/1P7/KL7 w p 1",
  "7lk/7p1/9/9/9/9/9/9/4K4 b P 1",
  "8k/9/8G/9/9/9/9/9/4K4 b P 1",
  "7sk/7p1/8G/9/9/9/9/9/4K4 b P 1",
  "3lk4/9/4G4/2B6/9/9/9/9/4K4 b P 1",
  "R2gk4/6S2/4G4/9/9/9/9/9/4K4 b P 1",
  "4k4/9/9/9/4r4/9/9/4G4/4K4 b - 1",
  "4k4/9/9/9/9/9/4P4/9/4K4 b P 1",
  "4k4/4P4/2N6/9/9/9/9/9/L3K4 b PLN 1",
  "l3k4/9/9/9/9/9/2n6/4p4/4K4 w pln 1",
  "4k4/9/2S3G2/1B7/9/9/9/9/4K4 b - 1",
  "4k4/9/9/9/9/9/9/4r4/4K4 b G 1",
  "4k4/9/9/9/1b2R2L1/9/9/9/4K4 b - 1",
  "4k4/9/9/9/2+B1+R4/9/9/9/4K4 b - 1",
  "9/9/9/9/4k4/4R4/9/9/4K4 b - 1",
  "4k4/9/9/4+p4/4R4/9/9/9/4K4 b - 1",
  "9/9/9/9/4R4/9/9/9/9 b P 1",
  "9/9/9/9/4k4/4K4/9/9/9 w - 1",
];
export const craftedPositions = craftedPositionSFENs.map(positionOf);
export const positions = [...recordedPositions, ...handicapPositions, ...craftedPositions];
export const samplePositions = [new Position(), ...everyNth(recordedPositions, 50), ...handicapPositions, ...craftedPositions];
export const fewPositions = [new Position(), recordedPositions.at(-1), craftedPositions[0], handicapPositions.at(-1)];

// 候補の手は、手番の側の駒から縦横斜めと桂の筋にある升への手とその成る手、相手の駒から隣の升への手、
// 持っている駒を全部の升へ打つ手と、持っていない駒を数升へ打つ手。確認で弾かれる手の多くはこの中にある。
// 盤の外へ出る手は、駒ごとに、同じ筋の 0 段・10 段と、同じ段の 0 筋の升へ動かす手で作る。
function candidateMoves(position) {
  const moves = [];
  for (const from of position.board.listNonEmptySquares()) {
    const own = position.board.at(from).color === position.color;
    for (const to of Square.all) {
      const { ok, distance } = vectorToDirectionAndDistance(to.x - from.x, to.y - from.y);
      if (ok && (own || distance === 1)) {
        const move = position.createMove(from, to);
        moves.push(move, move.withPromote());
      }
    }
  }
  const hand = position.hand(position.color);
  for (const type of handPieceTypes) {
    const targets = hand.count(type) > 0 ? Square.all : [new Square(5, 1), new Square(5, 5), new Square(1, 9)];
    for (const to of targets) {
      moves.push(position.createMove(type, to));
    }
  }
  return moves;
}
const offBoardMoves = (position) =>
  position.board
    .listNonEmptySquares()
    .flatMap((from) => [new Square(from.file, 0), new Square(0, from.rank), new Square(from.file, 10)].map((to) => [from, to]))
    .map(([from, to]) => position.createMove(from, to));

// 欄を1つだけ崩した指し手。確認のどの分かれ道で弾かれるかを見る。
const brokenVariantsOf = (move) =>
  variantsOf(move)
    .slice(1)
    .filter((variant) => variant !== null);

export const plays = [...recordedPlays.values()].map(({ sfen, usi }) => {
  const before = positionOf(sfen);
  return { before, usi, move: before.createMoveByUSI(usi) };
});
// 題材の全部の指し手を、1つ前の局面と1つ前の手（無ければ undefined）と組にしたもの。
export const playsAfterMoves = [...recordedPlaysAfterMoves.values()].map(({ sfen, usi, lastSFEN, lastUSI }) => {
  const before = positionOf(sfen);
  const lastMove = lastUSI === undefined ? undefined : positionOf(lastSFEN).createMoveByUSI(lastUSI);
  return { before, move: before.createMoveByUSI(usi), lastMove };
});
const candidatePlays = craftedPositions.flatMap((before) =>
  [...candidateMoves(before), ...offBoardMoves(before)].map((move) => ({ before, move })),
);
const brokenPlays = everyNth(plays, 4).flatMap(({ before, move }) =>
  brokenVariantsOf(move).map((variant) => ({ before, move: variant })),
);
export const validationPlays = [...plays, ...brokenPlays, ...candidatePlays];

// 指す・戻すは、題材の全部の指し手と、確認で弾かれる手から間引いたもので呼ぶ。確認しないで指す手も同じ手で呼ぶ。
// 戻すは指した後の局面から同じ指し手で呼び、指して戻した局面を指す前の局面と比べられるようにする。
export const movingPlays = [...plays, ...everyNth([...brokenPlays, ...candidatePlays], 6)];
export const forcedPlays = everyNth([...brokenPlays, ...candidatePlays], 6);
export const doneMoves = (playsToDo, option) =>
  playsToDo.flatMap(({ before, move }) => {
    const after = copyPosition(before);
    return after.doMove(move, option) ? [{ after: positionOf(after.sfen), move }] : [];
  });

const positionSFENs = positions.map((position) => position.sfen);
const standardSFEN = InitialPositionSFEN.STANDARD;
const [standardBoard, , standardHand] = standardSFEN.split(" ");
const sfenVariants = [
  `sfen ${standardSFEN}`,
  `sfen ${standardBoard} b ${standardHand}`,
  `${standardBoard} b ${standardHand}`,
  ...["0", "-1", "123", "abc", "a1", "1.5", "", "１", "99999999999999999999"].map(
    (ply) => `${standardBoard} w ${standardHand} ${ply}`,
  ),
  "9/9/9/9/9/9/9/9/9 b 2P 1",
  "P8/9/9/9/9/9/9/9/p8 b - 1",
  "kkk6/9/9/9/9/9/9/9/KKK6 w - 1",
  "9/9/9/9/9/9/9/9/9 b 18P18p 1",
  "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b 99P 1",
];
export const brokenPositionSFENs = [
  "",
  " ",
  "sfen",
  "sfen ",
  "startpos",
  `position sfen ${standardSFEN}`,
  `sfen sfen ${standardSFEN}`,
  `sfen ${standardBoard} b`,
  `${standardBoard} b`,
  `${standardBoard}`,
  `${standardSFEN} 2`,
  `${standardSFEN} `,
  ` ${standardSFEN}`,
  `${standardBoard}  b ${standardHand} 1`,
  `${standardBoard}\tb\t${standardHand}\t1`,
  `${standardBoard} x ${standardHand} 1`,
  `${standardBoard} B ${standardHand} 1`,
  `${standardBoard} b K 1`,
  `${standardBoard} b 123P 1`,
  `${standardBoard} b  1`,
  `9/9/9/9/9/9/9/9 b - 1`,
  `9/9/9/9/9/9/9/9/10 b - 1`,
  `9/9/9/9/9/9/9/9/8+ b - 1`,
  `${standardBoard} b - 😀`,
  `😀 b - 1`,
];
// 利きを調べるときに仮に変える升。駒があるものとする升、無いものとする升、その両方。
export const powerDetectionOptions = [
  { filled: new Square(5, 8) },
  { ignore: new Square(5, 8) },
  { filled: new Square(5, 6), ignore: new Square(5, 8) },
  { ignore: new Square(5, 1) },
];
export const allPositionSFENs = [...positionSFENs, ...sfenVariants, ...brokenPositionSFENs];
export const usiMovesOnPositions = ["", "7g7f", "7g7f+", "P*5e", "p*5e", "5e5f", "1a1b", "K*5e", "+P*5e", "7g7j", "7g"];
