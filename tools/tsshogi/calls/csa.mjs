import { Color, SpecialMoveType, anySpecialMove, getCSASpecialMoveName, getSpecialMoveByName, specialMove } from "tsshogi";
import { entry } from "./encode.mjs";

const colors = Object.values(Color);

// CSA の特殊な手の全部の語と、語でない文字列。JKF の特殊な手の語のうち CSA に無いもの（`MATTA`・`ERROR`）と、
// 取り込んだ読み手が足した `FUUJITE` も並べる。
const names = [
  "CHUDAN",
  "TORYO",
  "MAX_MOVES",
  "JISHOGI",
  "HIKIWAKE",
  "SENNICHITE",
  "TSUMI",
  "FUZUMI",
  "TIME_UP",
  "ILLEGAL_MOVE",
  "+ILLEGAL_ACTION",
  "-ILLEGAL_ACTION",
  "KACHI",
  "MATTA",
  "ERROR",
  "FUUJITE",
  "",
  "toryo",
  "%TORYO",
  "封じ手",
];

const specialMoves = [...Object.values(SpecialMoveType).map(specialMove), ...["封じ手", "", "TORYO"].map(anySpecialMove)];

export default {
  getSpecialMoveByName: names.flatMap((name) =>
    colors.map((color) => entry(undefined, [name, color], () => getSpecialMoveByName(name, color))),
  ),
  getCSASpecialMoveName: specialMoves.flatMap((move) =>
    colors.map((color) => entry(undefined, [move, color], () => getCSASpecialMoveName(move, color))),
  ),
};
