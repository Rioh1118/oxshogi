// tsshogi の `position` の関数と中身の呼び出し。正解の `position.json` になる。

import {
  InitialPositionSFEN,
  InitialPositionType,
  PieceType,
  Position,
  Square,
  countExistingPieces,
  countNotExistingPieces,
  handPieceTypes,
  initialPositionTypeToSFEN,
  isPromotableRank,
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
} from "./inputs.mjs";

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
  "Position.checked": method(positions, (position) => position.checked),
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
  ],
  "Position.isPawnDropMate": [
    ...validationPlays
      .filter(({ move }) => !(move.from instanceof Square) && move.pieceType === PieceType.PAWN)
      .map(({ before, move }) => entry(before, [move], () => before.isPawnDropMate(move))),
    ...plays.slice(0, 20).map(({ before, move }) => entry(before, [move], () => before.isPawnDropMate(move))),
  ],
  "Position.isValidMove": validationPlays.map(({ before, move }) =>
    entry(before, [move], () => before.isValidMove(move)),
  ),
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
  "Position.sfen": method(positions, (position) => position.sfen),
  "Position.getSFEN": methodWith(samplePositions, [-1, 0, 1, 2, 123], (position, ply) => position.getSFEN(ply)),
  "Position.resetBySFEN": [
    ...mutator([new Position()], allPositionSFENs.map((sfen) => [sfen]), copyPosition, (position, sfen) =>
      position.resetBySFEN(sfen),
    ),
    ...mutator([craftedPositions[0]], brokenPositionSFENs.map((sfen) => [sfen]), copyPosition, (position, sfen) =>
      position.resetBySFEN(sfen),
    ),
  ],
  "static Position.isValidSFEN": fn(allPositionSFENs, (sfen) => Position.isValidSFEN(sfen)),
  "static Position.newBySFEN": fn(allPositionSFENs, (sfen) => Position.newBySFEN(sfen)),
  "Position.copyFrom": mutator(fewPositions, fewPositions.map((position) => [position]), copyPosition, (position, other) =>
    position.copyFrom(other),
  ),
  "Position.clone": method(samplePositions, (position) => position.clone()),
  countExistingPieces: fn(samplePositions, countExistingPieces),
  countNotExistingPieces: fn(samplePositions, countNotExistingPieces),
};
