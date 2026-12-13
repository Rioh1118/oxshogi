// 境目の差分テスト（列と位置）: 編集と今の手の操作の列（data/tsshogi-edits.json）、千日手の判定の列
// （data/tsshogi-repetitions.json）、棋譜の中の位置（data/tsshogi-paths.json）の正解を、WASM の版とカーソルで流す。
// 読み方は Rust の tests/tsshogi_calls/edits.rs・repetitions.rs・paths.rs と同じ。

import assert from "node:assert/strict";
import { test } from "node:test";
import { exportJKFString, Record, RecordCursor } from "./load.mjs";
import { applyStep, readData, recordArg } from "./golden.mjs";

const indexIn = (record) => {
  const ids = record.nodes().map((node) => node.id);
  return (id) => {
    const at = ids.indexOf(id);
    return at < 0 ? null : at;
  };
};

// 列1つを流し、tsshogi と違った最初の観測を返す（edits.rs の first_difference）。
function firstEditDifference(sequence) {
  const state = { record: new Record(sequence.initialPosition) };
  state.cursor = new RecordCursor(state.record);
  let expectedJkf = JSON.parse(exportJKFString(state.record));
  for (const [at, [name, ...args]] of sequence.steps.entries()) {
    const outcome = applyStep(state, name, args);
    if (outcome === undefined) return `${at}: テストが知らない操作 ${name}`;
    const { record, cursor } = state;
    const actual = { ...outcome, current: indexIn(record)(cursor.current), sfen: cursor.sfen };
    const current = record.node(cursor.current);
    if (current) {
      actual.isCheck = current.isCheck;
      actual.nextColor = current.nextColor;
    }
    actual.usi = cursor.usi(record);
    actual.activeBranch = record
      .nodes()
      .flatMap((node, index) => (cursor.isActiveBranch(record, node.id) !== node.isFirstBranch ? [index] : []));
    const { jkf, ...expected } = sequence.observations[at];
    if (jkf !== undefined) expectedJkf = jkf;
    const written = JSON.parse(exportJKFString(record));
    try {
      assert.deepStrictEqual(actual, expected);
      assert.deepStrictEqual(written, expectedJkf);
    } catch {
      return `${at} 番目の操作 ${JSON.stringify([name, ...args])} の後: tsshogi ${JSON.stringify(expected)}, WASM ${JSON.stringify(actual)}`;
    }
  }
  return undefined;
}

// 今の局面の SFEN と、今の局面・開始局面の回数、千日手、連続王手の千日手（repetitions.rs の observe）。
function observeRepetition({ cursor, record }) {
  return {
    sfen: cursor.sfen,
    count: cursor.getRepetitionCount(cursor.position),
    startCount: cursor.getRepetitionCount(record.initialSfen),
    repetition: cursor.repetition,
    perpetualCheck: cursor.perpetualCheck ?? null,
  };
}

function firstRepetitionDifference(sequence) {
  const state = { record: recordArg(sequence.this).record };
  state.cursor = new RecordCursor(state.record);
  const start = observeRepetition(state);
  try {
    assert.deepStrictEqual(start, sequence.start);
  } catch {
    return `開始局面: tsshogi ${JSON.stringify(sequence.start)}, WASM ${JSON.stringify(start)}`;
  }
  for (const [at, [name, ...args]] of sequence.steps.entries()) {
    const outcome = applyStep(state, name, args);
    if (outcome === undefined) return `${at}: テストが知らない操作 ${name}`;
    const actual = { ...outcome, ...observeRepetition(state) };
    try {
      assert.deepStrictEqual(actual, sequence.observations[at]);
    } catch {
      return `${at} 番目の操作 ${JSON.stringify([name, ...args])} の後: tsshogi ${JSON.stringify(sequence.observations[at])}, WASM ${JSON.stringify(actual)}`;
    }
  }
  return undefined;
}

const pathArg = (entry) => ({
  ply: entry.ply,
  selections: entry.selections.map(([ply, branchIndex]) => ({ ply, branchIndex })),
});
const pathOut = (path) => ({
  ply: path.ply,
  selections: path.selections.map((selection) => [selection.ply, selection.branchIndex]),
});
const throws = (run) => {
  try {
    run();
    return false;
  } catch {
    return true;
  }
};

// 棋譜1つの位置の正解を全部引き、違ったものを返す（paths.rs の record_differences）。
function pathDifferences(entry) {
  const { record, ids } = recordArg(entry.record);
  const index = (id) => {
    const at = ids.indexOf(id);
    return at < 0 ? null : at;
  };
  const found = [];
  const differ = (what, expected, actual) => {
    try {
      assert.deepStrictEqual(actual, expected);
    } catch {
      found.push(`${JSON.stringify(entry.record).slice(0, 80)} ${what}: tsshogi ${JSON.stringify(expected)}, WASM ${JSON.stringify(actual)}`);
    }
  };
  for (const [at, expected] of entry.nodes.entries()) {
    const path = pathArg(expected);
    differ(`ノード ${at} の位置`, { ply: expected.ply, selections: expected.selections }, pathOut(record.nodePath(ids[at])));
    const lookup = record.findNode(path);
    differ(`ノード ${at} の位置で引いたノード`, at, lookup.missing === null ? index(lookup.reached) : null);
    differ(`ノード ${at} の位置の局面`, expected.sfen, record.positionAt(path));
  }
  for (const expected of entry.notFound) {
    const path = pathArg(expected);
    const lookup = record.findNode(path);
    let actual;
    if (lookup.missing === null) {
      actual = { reachedTo: index(lookup.reached) };
    } else {
      actual = {
        reached: index(lookup.reached),
        sfen: record.nodeSfen(lookup.reached),
        kind: lookup.missing.type,
        atPly: lookup.missing.ply,
      };
      if (lookup.missing.type === "missingBranch") actual.branchIndex = lookup.missing.branchIndex;
    }
    const { selections: _, ply: __, ...wanted } = expected;
    differ(`着かない位置 ${JSON.stringify(expected)}`, wanted, actual);
    differ(
      `着かない位置 ${JSON.stringify(expected)} の局面`,
      true,
      throws(() => record.positionAt(path)) && throws(() => record.lineThrough(path)),
    );
  }
  for (const expected of entry.lines) {
    const rows = record.lineThrough(record.nodePath(ids[expected.node]));
    differ(`ノード ${expected.node} を通る手順`, expected.line, rows.map((row) => index(row.node.id)));
    // 行の局面は、tsshogi でそのノードの位置を辿って着いた局面と比べる。
    differ(
      `ノード ${expected.node} を通る手順の、局面が違う手数`,
      [],
      rows.filter((row) => entry.nodes[index(row.node.id)].sfen !== row.sfen).map((row) => row.node.ply),
    );
    // 行の表示の文字列は、ノードの表示の文字列（関数ごとの正解の Node.displayText と比べる）と同じ。
    differ(
      `ノード ${expected.node} を通る手順の、表示の文字列が違う手数`,
      [],
      rows.filter((row) => row.displayText !== record.nodeDisplayText(row.node.id)).map((row) => row.node.ply),
    );
  }
  return found;
}

const editDifferences = (golden) =>
  golden.sequences.flatMap((sequence, at) => {
    const found = firstEditDifference(sequence);
    return found === undefined ? [] : [`列 ${at}: ${found}`];
  });

const repetitionDifferences = (golden) =>
  golden.sequences.flatMap((sequence, at) => {
    const found = firstRepetitionDifference(sequence);
    return found === undefined ? [] : [`列 ${at} ${sequence.name ?? ""}: ${found}`];
  });

test("編集と今の手の操作の列が全部 tsshogi と同じ", (t) => {
  const golden = readData("tsshogi-edits.json");
  assert.equal(golden.tsshogi, "2.3.4");
  assert.equal(golden.sequences.length, golden.random.sequences);
  t.diagnostic(`列 ${golden.sequences.length} 本、操作 ${golden.sequences.reduce((n, s) => n + s.steps.length, 0)} 件`);
  assert.deepEqual(editDifferences(golden), []);
});

test("千日手の判定の列が全部 tsshogi と同じ", (t) => {
  const golden = readData("tsshogi-repetitions.json");
  assert.equal(golden.tsshogi, "2.3.4");
  // 題材の棋譜の列が読めずに0件になったことを「違いが無い」と読ませないための下限。
  assert.ok(golden.sequences.length >= 70, String(golden.sequences.length));
  t.diagnostic(`列 ${golden.sequences.length} 本、操作 ${golden.sequences.reduce((n, s) => n + s.steps.length, 0)} 件`);
  assert.deepEqual(repetitionDifferences(golden), []);
});

test("棋譜の中の位置が全部 tsshogi と同じノードと局面に着く", (t) => {
  const golden = readData("tsshogi-paths.json");
  assert.equal(golden.tsshogi, "2.3.4");
  const count = (field) => golden.records.reduce((n, entry) => n + entry[field].length, 0);
  // 正解の読みが壊れて0件になったことを「違いが無い」と読ませないための下限（paths.rs と同じ）。
  assert.ok(count("nodes") >= 2600 && count("notFound") >= 140 && count("lines") >= 140);
  t.diagnostic(`位置 ${count("nodes")} 件、着かない位置 ${count("notFound")} 件、手順 ${count("lines")} 本`);
  assert.deepEqual(golden.records.flatMap(pathDifferences), []);
});

test("列の正解の観測を1つ変えると違いになる", () => {
  const edits = readData("tsshogi-edits.json");
  edits.sequences = [edits.sequences[0]];
  edits.sequences[0].observations[5].current += 1;
  assert.equal(editDifferences(edits).length, 1);
  const repetitions = readData("tsshogi-repetitions.json");
  repetitions.sequences = [repetitions.sequences[0]];
  repetitions.sequences[0].observations[0].count += 1;
  assert.equal(repetitionDifferences(repetitions).length, 1);
});

test("位置の正解の着いたノードを変えると違いになる", () => {
  const golden = readData("tsshogi-paths.json");
  const entry = golden.records[1];
  entry.notFound[0].reached += 1;
  assert.equal(pathDifferences(entry).length, 1);
});
