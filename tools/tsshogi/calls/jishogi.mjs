// 持将棋の点数と入玉宣言の呼び出し（tsshogi の position モジュールの名前なので、position.json に並べる）。
//
// 題材の全部の局面（inputs.mjs の positions）と、入玉の局面を作ったもので呼ぶ。作った局面は、宣言する側の玉を敵陣の
// 2段目に置き、敵陣に10枚の駒を置いて、持ち駒で点数を境目（23・24・26・27・28・30・31 点）に合わせる。条件を1つずつ
// 崩した局面（玉が敵陣に無い、王手がかかっている、敵陣の駒が9枚、手番が違う、玉が無い）も作る。後手の局面は先手の
// 局面を盤ごと回して作り、局面に無い駒を後手に足す形（駒落ち）も作る。

import { JishogiDeclarationRule, countJishogiDeclarationPoint, countJishogiPoint, judgeJishogiDeclaration } from "tsshogi";
import { entry } from "./encode.mjs";
import { colors, positionOf, positions } from "./inputs.mjs";

const swapCase = (text) => text.replace(/[A-Za-z]/g, (c) => (c === c.toUpperCase() ? c.toLowerCase() : c.toUpperCase()));

// 局面を盤ごと 180 度回し、先手と後手を入れ替える。
function rotate(sfen) {
  const [board, color, hand] = sfen.split(" ");
  const rows = board
    .split("/")
    .reverse()
    .map((row) => swapCase((row.match(/\+?[A-Za-z]|\d/g) ?? []).reverse().join("")));
  return `${rows.join("/")} ${color === "b" ? "w" : "b"} ${hand === "-" ? "-" : swapCase(hand)} 1`;
}

// 1組の駒（玉を除く）から、使った枚数を引いた残りを SFEN の持ち駒の文字で返す。
const fullSet = { R: 2, B: 2, G: 4, S: 4, N: 4, L: 4, P: 18 };
function remainder(used) {
  return Object.entries(fullSet)
    .map(([letter, total]) => [letter, total - (used[letter] ?? 0)])
    .filter(([, n]) => n > 0)
    .map(([letter, n]) => `${n > 1 ? n : ""}${letter}`)
    .join("");
}

// 先手が宣言する局面。玉は５二、敵陣に と金を `invading` 枚（３段目に9枚、２段目の９二に1枚）、持ち駒で `point` 点に合わせる。
// 残りの駒は、`withRest` なら後手の持ち駒にし、偽なら局面から除く。
function declaringPosition({ point, invading = 10, king = "5b", check = false, color = "b", withRest = true }) {
  const big = Math.min(4, Math.floor((point - invading) / 5));
  const pawns = point - invading - big * 5;
  const rooks = Math.min(2, big);
  const bishops = big - rooks;
  const hand = `${rooks ? `${rooks}R` : ""}${bishops ? `${bishops}B` : ""}${pawns ? `${pawns}P` : ""}`;
  const used = { R: rooks, B: bishops, P: invading + pawns, G: check ? 1 : 0 };
  const rank1 = check ? "5g3" : "9";
  const rank2 = { "5b": invading >= 10 ? "+P3K4" : "4K4", none: invading >= 10 ? "+P8" : "9", "5d": invading >= 10 ? "+P8" : "9" }[king];
  const rank3 = "+P+P+P+P+P+P+P+P+P";
  const rank4 = king === "5d" ? "4K4" : "9";
  const board = [rank1, rank2, rank3, rank4, "9", "9", "9", "9", "4k4"].join("/");
  const rest = withRest ? swapCase(remainder(used)) : "";
  const hands = `${hand}${rest}` || "-";
  return `${board} ${color} ${hands} 1`;
}

const boundaryPoints = [23, 24, 26, 27, 28, 30, 31];
const blackDeclarations = [
  ...boundaryPoints.map((point) => declaringPosition({ point })),
  declaringPosition({ point: 31, king: "5d" }),
  declaringPosition({ point: 31, check: true }),
  declaringPosition({ point: 31, invading: 9 }),
  declaringPosition({ point: 31, color: "w" }),
  declaringPosition({ point: 31, king: "none" }),
];
const handicapDeclarations = boundaryPoints.map((point) => declaringPosition({ point: point - 10, withRest: false }));
const declarationSFENs = [
  ...blackDeclarations,
  ...blackDeclarations.map(rotate),
  ...handicapDeclarations.map(rotate),
];
export const declarationPositions = declarationSFENs.map(positionOf);

const allPositions = [...positions, ...declarationPositions];
const rules = Object.values(JishogiDeclarationRule);

export default {
  countJishogiPoint: allPositions.flatMap((position) =>
    colors.map((color) => entry(undefined, [position, color], () => countJishogiPoint(position, color))),
  ),
  countJishogiDeclarationPoint: allPositions.flatMap((position) =>
    colors.map((color) => entry(undefined, [position, color], () => countJishogiDeclarationPoint(position, color))),
  ),
  judgeJishogiDeclaration: allPositions.flatMap((position) =>
    rules.flatMap((rule) =>
      colors.map((color) => entry(undefined, [rule, position, color], () => judgeJishogiDeclaration(rule, position, color))),
    ),
  ),
};
