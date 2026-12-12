// crates/oxshogi/data/tests/ の棋譜を tsshogi で読み、結果を crates/oxshogi/data/tsshogi/ に書き出す。
// cargo test はこの結果を Node なしで読み、Rust の結果と比べる。形と置き場の理由は docs/decisions.md の判断ログ。

import { readFileSync, readdirSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import {
  Move,
  exportJKF,
  formatKIFMove,
  importCSA,
  importJKFString,
  importKI2,
  importKIF,
} from "tsshogi";

const here = dirname(fileURLToPath(import.meta.url));
const crateData = join(here, "..", "..", "crates", "oxshogi", "data");
const inputRoot = join(crateData, "tests");
const outputRoot = join(crateData, "tsshogi");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

const importers = {
  kif: importKIF,
  kifu: importKIF,
  ki2: importKI2,
  ki2u: importKI2,
  csa: importCSA,
  json: importJKFString,
};

// tsshogi は文字列を受け取り、文字コードは呼び出し側が決める。Rust のテストも同じ規則で文字列にするので、
// 比べるのは読み手だけになる。UTF-8 として読めなければ Shift_JIS とする。
function decode(bytes) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("shift_jis").decode(bytes);
  }
}

function listInputs(dir) {
  return readdirSync(dir, { withFileTypes: true })
    .flatMap((entry) => {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) {
        return listInputs(path);
      }
      const dot = entry.name.lastIndexOf(".");
      return dot >= 0 && Object.hasOwn(importers, entry.name.slice(dot + 1)) ? [path] : [];
    })
    .sort();
}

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

function readWithTsshogi(path) {
  const extension = path.split(".").pop();
  const record = importers[extension](decode(readFileSync(path)));
  if (record instanceof Error) {
    return { error: record.message };
  }
  const nodes = [];
  record.forEach((node) => nodes.push(describeNode(node)));
  return { jkf: exportJKF(record), nodes };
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
for (const path of listInputs(inputRoot)) {
  const input = relative(inputRoot, path).split(sep).join("/");
  const golden = { tsshogi: tsshogiVersion, input, ...readWithTsshogi(path) };
  const output = join(outputRoot, `${input}.json`);
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, `${formatJson(golden)}\n`);
}
