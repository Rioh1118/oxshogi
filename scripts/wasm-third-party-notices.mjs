#!/usr/bin/env node
// WASM のパッケージの `.wasm` に組み込まれる Rust の crate の著作権の表示を、1つの Markdown にまとめて書く。
// npm のパッケージに入れる（`scripts/pack-wasm.sh`）。MIT などは、配る物に著作権の表示とライセンスの本文を
// 入れることを求める。npm の利用者の道具はパッケージの中のファイルしか読まないので、ここで集めて入れる。
//
//   node scripts/wasm-third-party-notices.mjs <書く先>
//
// 組み込まれる crate は、`Cargo.lock` の解決で `oxshogi-wasm` から wasm32 の通常の依存を辿ったもの。
// proc-macro はビルドのときだけ動き、`.wasm` に入らないので、その先を辿らない。
// 本文は、crate のソースにあるライセンスのファイル（`LICENSE*`・`COPYING*`・`COPYRIGHT*`・`NOTICE*`）を写す。
// MIT と Apache-2.0 のどちらかを選べる crate は MIT を選び、Apache-2.0 の本文を写さない。

import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const out = process.argv[2];
if (!out) {
  console.error("usage: node scripts/wasm-third-party-notices.mjs <output>");
  process.exit(2);
}

const metadata = JSON.parse(
  execFileSync(
    "cargo",
    ["metadata", "--format-version", "1", "--locked", "--filter-platform", "wasm32-unknown-unknown"],
    { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  ),
);
const packages = new Map(metadata.packages.map((p) => [p.id, p]));
const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
const isProcMacro = (p) => p.targets.some((t) => t.kind.includes("proc-macro"));

const root = metadata.packages.find((p) => p.name === "oxshogi-wasm" && p.source === null);
const linked = new Set();
const stack = [root.id];
while (stack.length > 0) {
  const id = stack.pop();
  if (linked.has(id)) continue;
  linked.add(id);
  for (const dep of nodes.get(id).deps) {
    const normal = dep.dep_kinds.some((k) => k.kind === null);
    if (normal && !isProcMacro(packages.get(dep.pkg))) stack.push(dep.pkg);
  }
}

// workspace の crate（oxshogi と oxshogi-wasm）の表示は、パッケージの `LICENSE` と `NOTICE.md` が持つ。
const thirdParty = [...linked]
  .map((id) => packages.get(id))
  .filter((p) => p.source !== null)
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

const LICENSE_FILE = /^(licen[cs]e|copying|copyright|notice)/i;
const choosesMit = (expression) => /\bMIT\b/.test(expression) && /\bOR\b|\//.test(expression);

const sections = thirdParty.map((p) => {
  const directory = dirname(p.manifest_path);
  const files = readdirSync(directory)
    .filter((name) => LICENSE_FILE.test(name))
    .filter((name) => !(choosesMit(p.license) && /apache/i.test(name)))
    .sort();
  if (files.length === 0) {
    throw new Error(`${p.name} ${p.version}: no license file in ${directory}`);
  }
  const texts = files.map((name) => {
    const text = readFileSync(join(directory, name), "utf8").trimEnd();
    return `#### ${name}\n\n\`\`\`text\n${text}\n\`\`\``;
  });
  const source = p.repository ? `\n\n${p.repository}` : "";
  return `## ${p.name} ${p.version}\n\nLicense: ${p.license}${source}\n\n${texts.join("\n\n")}`;
});

const header = [
  "# Third-party notices",
  "",
  "The WebAssembly module in this package (`oxshogi_wasm_bg.wasm`) contains the following Rust crates.",
  "Where a crate is offered under MIT or Apache-2.0, it is used under MIT.",
  "The notices for oxshogi itself are in `LICENSE` and `NOTICE.md`.",
  "",
  "このパッケージの WebAssembly のモジュールに組み込んだ Rust の crate と、その著作権の表示とライセンスの本文。",
  "",
  ...thirdParty.map((p) => `- ${p.name} ${p.version} (${p.license})`),
].join("\n");

writeFileSync(out, `${header}\n\n${sections.join("\n\n")}\n`);
console.log(`${thirdParty.length} crates: ${out}`);
