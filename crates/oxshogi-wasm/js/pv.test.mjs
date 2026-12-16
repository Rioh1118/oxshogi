// 読み筋の手ごとの表示（formatUSIPVMoves）が、利用者がしていた1手ずつの呼び出し（parseUSIPV で読み、formatMove か
// formatKIFMove で書き、doMove で進め、positionFromSFEN で王手を見る）と同じ値を返すかを、題材の全部の手順で見る。

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  doMove,
  formatKIFMove,
  formatMove,
  formatUSIMove,
  formatUSIPVMoves,
  importRecord,
  parseUSIPV,
  positionFromSFEN,
} from "./load.mjs";
import { subjectExpectations, subjectText } from "./expected.mjs";

function oneByOne(sfen, usiMoves, options) {
  const { moves, invalid } = parseUSIPV(sfen, usiMoves);
  let position = sfen;
  let lastMove = options?.lastMove;
  const formatted = [];
  for (const played of moves) {
    const displayText = options?.kif
      ? formatKIFMove(played, lastMove ? { prev: lastMove } : null)
      : formatMove(position, played, { lastMove, compatible: options?.compatible ?? false });
    position = doMove(position, played);
    formatted.push({ displayText, color: played.color, isCheck: positionFromSFEN(position).checked });
    lastMove = played;
  }
  return { moves: formatted, invalid };
}

// 題材の棋譜の、末端ごとの手順。開始局面の SFEN と、特殊な指し手の前までの手。
function linesOfSubjects() {
  const lines = [];
  for (const { input } of subjectExpectations()) {
    let record;
    try {
      record = importRecord(subjectText(input)).record;
    } catch {
      continue;
    }
    for (const node of record.nodes().filter((node) => node.next === null)) {
      const [start, ...rows] = record.lineThrough(record.nodePath(node.id));
      const moves = [];
      for (const row of rows) {
        if (row.node.move.from === undefined) break;
        moves.push(row.node.move);
      }
      lines.push({ input, sfen: start.sfen, moves });
    }
  }
  return lines;
}

test("題材の全部の手順で、formatUSIPVMoves が1手ずつ呼んだ結果と同じ", (t) => {
  const lines = linesOfSubjects();
  t.diagnostic(`手順 ${lines.length} 本、手 ${lines.reduce((sum, line) => sum + line.moves.length, 0)} 個`);
  // 題材の読みが壊れて手順が減ったことを「違いが無い」と読ませないための下限。
  assert.ok(lines.length >= 87, String(lines.length));
  for (const { input, sfen, moves } of lines) {
    const usiMoves = moves.map(formatUSIMove);
    const half = Math.floor(moves.length / 2);
    const cases = [
      [sfen, usiMoves],
      [sfen, usiMoves, { compatible: true }],
      [sfen, usiMoves, { kif: true }],
      // 途中に読めない手を挟む。
      [sfen, [...usiMoves.slice(0, half), "9z9z", ...usiMoves.slice(half)]],
    ];
    // 途中の局面から、前の手を lastMove に渡して始める（1手目の `同`）。
    if (half > 0) {
      let middle = sfen;
      for (const played of moves.slice(0, half)) middle = doMove(middle, played, { ignoreValidation: true });
      const lastMove = moves[half - 1];
      cases.push([middle, usiMoves.slice(half), { lastMove }], [middle, usiMoves.slice(half), { lastMove, kif: true }]);
    }
    for (const [start, pv, options] of cases) {
      assert.deepEqual(formatUSIPVMoves(start, pv, options), oneByOne(start, pv, options), input);
    }
  }
});

test("formatUSIPVMoves は駒落ちの1手目を後手の手として書く", () => {
  const kyoOchi = "lnsgkgsn1/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
  const { moves } = formatUSIPVMoves(kyoOchi, ["3c3d", "7g7f"]);
  assert.deepEqual(
    moves.map((m) => [m.displayText, m.color]),
    [
      ["☖３四歩", "white"],
      ["☗７六歩", "black"],
    ],
  );
});
