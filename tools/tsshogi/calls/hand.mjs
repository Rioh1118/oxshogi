// tsshogi の `hand` の関数と中身の呼び出し。正解の `hand.json` になる。

import { Hand, handPieceTypes } from "tsshogi";
import { entry, fn, method, methodWith, mutator, copyHand } from "./encode.mjs";
import { colors, types, allHandSFENs, parsedHands, sampleHands, hands } from "./inputs.mjs";

export default {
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
};
