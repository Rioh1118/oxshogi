// crates/oxshogi/data/tests/ の棋譜を tsshogi で読み、結果を crates/oxshogi/data/tsshogi/ に書き出す。
// cargo test はこの結果を Node なしで読み、Rust の結果と比べる。形と置き場の理由は docs/decisions.md の判断ログ。

import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { Move, exportJKF, formatKIFMove } from "tsshogi";
import { crateData, readSubjects } from "./subjects.mjs";
import { encode, treeNodesOf } from "./calls/encode.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const outputRoot = join(crateData, "tsshogi");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

// 根から node までの、各手数で選んだ分岐の番号。docs/decisions.md の 4 の位置と同じ形。
function branchRoute(node) {
  const route = [];
  for (let current = node; current && current.ply > 0; current = current.prev) {
    route.unshift(current.branchIndex);
  }
  return route;
}

function describeNode(node) {
  const entry = { ply: node.ply, route: branchRoute(node), sfen: node.sfen };
  if (node.move instanceof Move) {
    const prev = node.prev?.move instanceof Move ? node.prev.move : undefined;
    entry.usi = node.move.usi;
    entry.kif = formatKIFMove(node.move, { prev });
  } else {
    entry.special = node.move.type;
  }
  return entry;
}

function describeRecord(record) {
  if (record instanceof Error) {
    return { error: record.message };
  }
  // 木の入力の欄（prev・move など）は、関数ごとの正解（calls/record.mjs）が、この棋譜を名前で指して使う。
  const tree = treeNodesOf(record);
  const nodes = [];
  record.forEach((node) => nodes.push({ ...describeNode(node), ...tree[nodes.length] }));
  return {
    jkf: exportJKF(record),
    initialPosition: record.initialPosition.sfen,
    metadata: encode(record.metadata),
    nodes,
  };
}

// 手（JKF の moves の要素と nodes の要素）ごとに1行にする。全部を字下げすると4倍近くに膨らみ、
// 1行にまとめると差分で何が変わったかを読めない。
function formatJson(value, depth = 0) {
  const expands = Array.isArray(value) ? depth <= 2 : depth <= 1;
  if (value === null || typeof value !== "object" || !expands) {
    return JSON.stringify(value);
  }
  const indent = "  ".repeat(depth + 1);
  const close = "  ".repeat(depth);
  if (Array.isArray(value)) {
    const items = value.map((item) => indent + formatJson(item, depth + 1));
    return items.length === 0 ? "[]" : `[\n${items.join(",\n")}\n${close}]`;
  }
  const fields = Object.entries(value)
    .filter(([, field]) => field !== undefined)
    .map(([key, field]) => `${indent}${JSON.stringify(key)}: ${formatJson(field, depth + 1)}`);
  return fields.length === 0 ? "{}" : `{\n${fields.join(",\n")}\n${close}}`;
}

rmSync(outputRoot, { recursive: true, force: true });
for (const { input, record } of readSubjects()) {
  const golden = { tsshogi: tsshogiVersion, input, ...describeRecord(record) };
  const output = join(outputRoot, `${input}.json`);
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, `${formatJson(golden)}\n`);
}
