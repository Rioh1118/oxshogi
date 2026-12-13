// 千日手の判定を、今の手の操作と編集の列の各操作の後に tsshogi で引き、crates/oxshogi/data/tsshogi-repetitions.json に
// 書き出す（#15）。cargo test は Node なしで読み、同じ列を Rust の `Record` と `RecordCursor` に流して比べる。
// 列の作り方は calls/record-repetition.mjs にある。種は calls/random.mjs と同じく OXSHOGI_RANDOM_SEED で替えられる。

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { repetitionGolden } from "./calls/record-repetition.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const output = join(here, "..", "..", "crates", "oxshogi", "data", "tsshogi-repetitions.json");

const tsshogiVersion = JSON.parse(
  readFileSync(join(here, "node_modules", "tsshogi", "package.json"), "utf8"),
).version;

const { random, sequences } = repetitionGolden();

// 列1つの操作と観測を1行ずつにする。差分で、どの操作の観測が変わったかを読める。
const rows = (items) => items.map((item) => `        ${JSON.stringify(item)}`).join(",\n");
const formatted = sequences.map(
  (sequence) =>
    "    {\n" +
    (sequence.name === undefined ? "" : `      "name": ${JSON.stringify(sequence.name)},\n`) +
    `      "this": ${JSON.stringify(sequence.this)},\n` +
    `      "start": ${JSON.stringify(sequence.start)},\n` +
    `      "steps": [\n${rows(sequence.steps)}\n      ],\n      "observations": [\n${rows(sequence.observations)}\n      ]\n    }`,
);
writeFileSync(
  output,
  `{\n  "tsshogi": ${JSON.stringify(tsshogiVersion)},\n  "random": ${JSON.stringify(random)},\n` +
    `  "sequences": [\n${formatted.join(",\n")}\n  ]\n}\n`,
);
