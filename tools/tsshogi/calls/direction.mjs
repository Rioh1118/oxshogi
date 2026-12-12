// tsshogi の `direction` の関数と中身の呼び出し。正解の `direction.json` になる。

import {
  directionToDeltaMap,
  directionToHDirection,
  directionToVDirection,
  directions,
  movableDirections,
  resolveMoveType,
  reverseDirection,
  vectorToDirectionAndDistance,
} from "tsshogi";
import { entry, fn, constant } from "./encode.mjs";
import { range, allDirections, pieces } from "./inputs.mjs";

export default {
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
};
