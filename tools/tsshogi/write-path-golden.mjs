// 棋譜の中の位置（手数と分岐の選択の並び。docs/decisions.md の 4）を tsshogi で辿った結果を、
// crates/oxshogi/data/tsshogi-paths.json に書き出す。位置は tsshogi の名前ではないので、関数ごとの正解
// （docs/parity.md の表と突き合わせる data/tsshogi-calls/）とは別のファイルにする。
//
// 棋譜は関数ごとの正解と同じ組（calls/record.mjs の records）を使い、題材は名前で書く。ノードは forEach の順の添字で書く。
// - nodes: 全部のノードの位置と、その位置を辿って着いた局面の SFEN
// - notFound: 着かない位置（末端の次の手数、無い番号の分岐）と、辿れた一番深いノード、進めなかった手数（atPly）
// - lines: 開始局面・各分岐の最初のノード・末端のノードを辿った後の、tsshogi の `moves`（その位置を通る1本の手順）

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { records } from "./calls/record.mjs";
import { encode, nodesOf } from "./calls/encode.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const output = join(here, "..", "..", "crates", "oxshogi", "data", "tsshogi-paths.json");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

// ノードの位置。根から辿り、最初でない分岐を選んだ手数だけを [手数, branchIndex] で書く。
function pathOf(node) {
  const selections = [];
  for (let current = node; current.prev; current = current.prev) {
    if (current.branchIndex !== 0) {
      selections.unshift([current.ply, current.branchIndex]);
    }
  }
  return { ply: node.ply, selections };
}

// 開始局面から1手ずつ進み、選択の無い手数は最初の分岐、ある手数はその番号の分岐へ切り替える。
// 進めない・切り替えられない所で止め、その前のノードと理由を返す。
function navigate(record, { ply, selections }) {
  record.goto(0);
  record.resetAllBranchSelection();
  const selected = new Map(selections);
  for (let at = 1; at <= ply; at++) {
    if (!record.goForward()) {
      return { kind: "noMove", atPly: at };
    }
    const branchIndex = selected.get(at) ?? 0;
    if (!record.switchBranchByIndex(branchIndex)) {
      record.goBack();
      return { kind: "missingBranch", atPly: at, branchIndex };
    }
  }
  return undefined;
}

function describe(record) {
  const nodes = nodesOf(record);
  const indexOf = new Map(nodes.map((node, index) => [node, index]));

  const reached = nodes.map((node) => {
    const path = pathOf(node);
    const failure = navigate(record, path);
    if (failure || record.current !== node) {
      throw new Error(`ノード ${indexOf.get(node)} の位置を辿れない`);
    }
    return { ...path, sfen: record.position.sfen };
  });

  // 末端の次の手数と、分岐点の子の手数に無い番号の分岐。
  const requests = nodes.flatMap((node) => {
    const path = pathOf(node);
    if (!node.next) {
      return [{ ply: node.ply + 1, selections: path.selections }];
    }
    let children = 0;
    for (let child = node.next; child; child = child.branch) {
      children += 1;
    }
    const ahead = node.ply + 3;
    return children >= 2 || !node.prev
      ? [{ ply: ahead, selections: [...path.selections, [node.ply + 1, children]] }]
      : [];
  });
  const notFound = requests.map((request) => {
    const failure = navigate(record, request);
    if (!failure) {
      throw new Error(`着かないはずの位置 ${JSON.stringify(request)} に着いた`);
    }
    return { ...request, reached: indexOf.get(record.current), sfen: record.position.sfen, ...failure };
  });

  // 開始局面、各分岐の最初のノード、末端のノード。
  const lines = nodes
    .filter((node) => !node.prev || !node.isFirstBranch || !node.next)
    .map((node) => {
      navigate(record, pathOf(node));
      return { node: indexOf.get(node), line: record.moves.map((move) => indexOf.get(move)) };
    });

  record.goto(0);
  record.resetAllBranchSelection();
  return { record: encode(record), nodes: reached, notFound, lines };
}

// 棋譜を1つずつ、その中の欄を1行ずつ書く。全部を字下げすると読む行が増え、1行に詰めると差分を読めない。
const formatted = records.map((record) => {
  const { record: name, nodes, notFound, lines } = describe(record);
  const rows = (items) => items.map((item) => `        ${JSON.stringify(item)}`).join(",\n");
  return (
    `    {\n      "record": ${JSON.stringify(name)},\n` +
    `      "nodes": [\n${rows(nodes)}\n      ],\n` +
    `      "notFound": [\n${rows(notFound)}\n      ],\n` +
    `      "lines": [\n${rows(lines)}\n      ]\n    }`
  );
});
writeFileSync(output, `{\n  "tsshogi": ${JSON.stringify(tsshogiVersion)},\n  "records": [\n${formatted.join(",\n")}\n  ]\n}\n`);
