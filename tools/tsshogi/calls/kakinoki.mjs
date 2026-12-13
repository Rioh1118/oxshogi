import { InitialPositionSFEN, Position, RecordMetadataKey, Square, formatKIFMove, kakinokiToMetadataKey, metadataKeyToKakinoki } from "tsshogi";
import { entry, fn } from "./encode.mjs";
import { handmadeMoves, playsAfterMoves, sampleMoves } from "./inputs.mjs";

// 標準のキーの全部の語と、語でない文字列。`Object.prototype` の名前（`toString` など）は、tsshogi が関数を返し、
// Rust の型で表せないので並べない（DIFF-003）。
const names = [
  ...Object.values(RecordMetadataKey).map(metadataKeyToKakinoki),
  "",
  "x",
  "手合割",
  "先手 ",
  " 先手",
  "先手：",
  "せんて",
  "Sente",
];

// KIF の指し手。題材の全部の指し手（直前の手と組）を、空白を足すかの両方で書く。ほかに、成った駒・成る手・打つ手の
// 字数の違い（空白を足す分かれ道）、駒落ちの初手、盤の外の升、成る打ち。
const handicapMoves = Object.values(InitialPositionSFEN)
  .map((sfen) => Position.newBySFEN(sfen))
  .flatMap((position) => position.listAttackers(new Square(5, 4)).map((from) => position.createMove(from, new Square(5, 4))))
  .filter((move) => move !== null);
const craftedMoves = [...sampleMoves, ...sampleMoves.map((move) => move.withPromote()), ...handicapMoves, ...handmadeMoves];
const kifMoves = [
  ...playsAfterMoves.flatMap(({ move, lastMove }) => [
    { move, options: { prev: lastMove } },
    { move, options: { prev: lastMove, padding: true } },
  ]),
  ...craftedMoves.flatMap((move) => [
    { move, options: undefined },
    { move, options: { prev: move, padding: true } },
    { move, options: { padding: false } },
    { move, options: { padding: true } },
  ]),
];

export default {
  kakinokiToMetadataKey: fn(names, kakinokiToMetadataKey),
  metadataKeyToKakinoki: fn(Object.values(RecordMetadataKey), metadataKeyToKakinoki),
  formatKIFMove: kifMoves.map(({ move, options }) => entry(undefined, [move, options], () => formatKIFMove(move, options))),
};
