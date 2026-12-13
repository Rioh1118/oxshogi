import {
  InitialPositionSFEN,
  InitialPositionType,
  Piece,
  PieceType,
  Position,
  Square,
  countExistingPieces,
  countNotExistingPieces,
  handPieceTypes,
  initialPositionTypeToSFEN,
  isPromotableRank,
  reverseColor,
} from "tsshogi";
import { entry, fn, constant, method, methodWith, mutator } from "./encode.mjs";
import {
  range,
  colors,
  copyPosition,
  craftedPositions,
  positions,
  samplePositions,
  fewPositions,
  plays,
  validationPlays,
  movingPlays,
  forcedPlays,
  doneMoves,
  brokenPositionSFENs,
  allPositionSFENs,
  usiMovesOnPositions,
  widenedSquares,
} from "./inputs.mjs";
import { breakString, createRandom, movesOnPositions, randomPositions, randomSettings, validMoves } from "./random.mjs";

// 利きの一覧を呼ぶ升。題材の全部の局面で、両方の玉の升と、局面ごとに1升ずつずらした3升（27 局面で盤の全部の升を回る）。
// 作った局面は、盤の外を2列ずつ広げた升の全部。
const kingTargets = positions.flatMap((position) =>
  colors
    .map((color) => position.board.findKing(color))
    .filter((square) => square !== undefined)
    .map((to) => ({ position, to })),
);
const craftedTargets = craftedPositions.flatMap((position) => widenedSquares.map((to) => ({ position, to })));
const attackTargets = [
  ...kingTargets,
  ...positions.flatMap((position, index) => [0, 27, 54].map((k) => ({ position, to: Square.all[(index + k) % 81] }))),
  ...craftedTargets,
];
// 駒ごとの利きの一覧は、玉の升と作った局面の升で、利いている駒とその手番を替えた駒で呼ぶ。利きの無い升は、升の駒で呼ぶ。
const attackerPieceTargets = [...kingTargets, ...craftedTargets].flatMap(({ position, to }) => {
  const attackers = position.listAttackers(to);
  const onBoard = (attackers.length > 0 ? attackers : [to]).map((square) => position.board.at(square)).filter((piece) => piece);
  const pieces = new Map(
    onBoard
      .flatMap((piece) => [piece, new Piece(reverseColor(piece.color), piece.type)])
      .map((piece) => [`${piece.color}:${piece.type}`, piece]),
  );
  return [...pieces.values()].map((piece) => ({ position, to, piece }));
});

// 種を固定した乱数で作った入力（random.mjs）。題材に無い形の局面と、そこで指せる手・指せない手、崩した SFEN と USI。
const random = createRandom(randomSettings.seed);
const randomWalked = randomPositions(random, randomSettings);
const randomPlays = movesOnPositions(random, randomWalked, randomSettings);
const randomPawnDrops = randomWalked.flatMap((position) => {
  const drops = validMoves(position).filter((move) => !(move.from instanceof Square) && move.pieceType === PieceType.PAWN);
  return drops.length === 0 ? [] : [{ position, move: random.pick(drops) }];
});
const brokenRandomSFENs = Array.from({ length: randomSettings.brokenSFENs }, () =>
  breakString(random, random.pick(randomWalked).sfen),
);
const brokenRandomUSIMoves = Array.from({ length: randomSettings.brokenUSIMoves }, () => {
  const position = random.pick(randomWalked);
  const moves = validMoves(position);
  const usi = moves.length === 0 ? "7g7f" : random.pick(moves).usi;
  return { position, usi: breakString(random, usi) };
});

/** 正解のファイルに書く、乱数の種と件数。 */
export const randomInputs = randomSettings;

export default {
  InitialPositionSFEN: constant(InitialPositionSFEN),
  initialPositionTypeToSFEN: fn(Object.values(InitialPositionType), initialPositionTypeToSFEN),
  isPromotableRank: colors.flatMap((color) =>
    range(-1, 11).map((rank) => entry(undefined, [color, rank], () => isPromotableRank(color, rank))),
  ),
  "Position.constructor": [entry(undefined, [], () => new Position())],
  "Position.board": method(samplePositions, (position) => position.board),
  "Position.color": method(samplePositions, (position) => position.color),
  "Position.blackHand": method(samplePositions, (position) => position.blackHand),
  "Position.whiteHand": method(samplePositions, (position) => position.whiteHand),
  "Position.hand": methodWith(samplePositions, colors, (position, color) => position.hand(color)),
  "Position.checked": method([...positions, ...randomWalked], (position) => position.checked),
  "Position.createMove": [
    ...plays.map(({ before, move }) => entry(before, [move.from, move.to], () => before.createMove(move.from, move.to))),
    ...samplePositions.flatMap((position) =>
      [new Square(5, 5), new Square(5, 9), new Square(0, 1), new Square(10, 1), ...handPieceTypes, PieceType.KING].map(
        (from) => entry(position, [from, new Square(5, 1)], () => position.createMove(from, new Square(5, 1))),
      ),
    ),
  ],
  "Position.createMoveByUSI": [
    ...plays.map(({ before, usi }) => entry(before, [usi], () => before.createMoveByUSI(usi))),
    ...methodWith(samplePositions.slice(0, 5), usiMovesOnPositions, (position, usi) => position.createMoveByUSI(usi)),
    ...brokenRandomUSIMoves.map(({ position, usi }) => entry(position, [usi], () => position.createMoveByUSI(usi))),
  ],
  "Position.isPawnDropMate": [
    ...validationPlays
      .filter(({ move }) => !(move.from instanceof Square) && move.pieceType === PieceType.PAWN)
      .map(({ before, move }) => entry(before, [move], () => before.isPawnDropMate(move))),
    ...plays.slice(0, 20).map(({ before, move }) => entry(before, [move], () => before.isPawnDropMate(move))),
    ...randomPawnDrops.map(({ position, move }) => entry(position, [move], () => position.isPawnDropMate(move))),
  ],
  "Position.listAttackers": attackTargets.map(({ position, to }) =>
    entry(position, [to], () => position.listAttackers(to)),
  ),
  "Position.listAttackersByPiece": attackerPieceTargets.map(({ position, to, piece }) =>
    entry(position, [to, piece], () => position.listAttackersByPiece(to, piece)),
  ),
  "Position.isValidMove": [
    ...validationPlays.map(({ before, move }) => entry(before, [move], () => before.isValidMove(move))),
    ...randomPlays.map(({ position, move }) => entry(position, [move], () => position.isValidMove(move))),
  ],
  "Position.doMove": [
    ...movingPlays.flatMap(({ before, move }) =>
      mutator([before], [[move]], copyPosition, (position, played) => position.doMove(played)),
    ),
    ...forcedPlays.flatMap(({ before, move }) =>
      mutator([before], [[move, { ignoreValidation: true }]], copyPosition, (position, played, option) =>
        position.doMove(played, option),
      ),
    ),
  ],
  "Position.undoMove": [...doneMoves(movingPlays), ...doneMoves(forcedPlays, { ignoreValidation: true })].flatMap(
    ({ after, move }) => mutator([after], [[move]], copyPosition, (position, played) => position.undoMove(played)),
  ),
  "Position.reset": mutator(fewPositions, Object.values(InitialPositionType).map((type) => [type]), copyPosition, (position, type) =>
    position.reset(type),
  ),
  "Position.sfen": method([...positions, ...randomWalked], (position) => position.sfen),
  "Position.getSFEN": methodWith(samplePositions, [-1, 0, 1, 2, 123], (position, ply) => position.getSFEN(ply)),
  "Position.resetBySFEN": [
    ...mutator([new Position()], allPositionSFENs.map((sfen) => [sfen]), copyPosition, (position, sfen) =>
      position.resetBySFEN(sfen),
    ),
    ...mutator([craftedPositions[0]], brokenPositionSFENs.map((sfen) => [sfen]), copyPosition, (position, sfen) =>
      position.resetBySFEN(sfen),
    ),
  ],
  "static Position.isValidSFEN": fn([...allPositionSFENs, ...brokenRandomSFENs], (sfen) => Position.isValidSFEN(sfen)),
  "static Position.newBySFEN": fn([...allPositionSFENs, ...brokenRandomSFENs], (sfen) => Position.newBySFEN(sfen)),
  "Position.copyFrom": mutator(fewPositions, fewPositions.map((position) => [position]), copyPosition, (position, other) =>
    position.copyFrom(other),
  ),
  "Position.clone": method(samplePositions, (position) => position.clone()),
  countExistingPieces: fn(samplePositions, countExistingPieces),
  countNotExistingPieces: fn(samplePositions, countNotExistingPieces),
};
