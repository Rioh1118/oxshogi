// tsshogi に無い API（正解の呼び出しが無いもの）を Node から呼ぶテストと、壊れた入力を渡しても同じインスタンスで
// 次の呼び出しが成功するテスト（要件 17）。tsshogi にある API は、calls.test.mjs などが正解と比べる。

import assert from "node:assert/strict";
import { test } from "node:test";
import * as api from "./load.mjs";

const {
  createMoveByUSI,
  decodeRecordBytes,
  encodeRecordText,
  importKIF,
  importRecord,
  importRecordBytes,
  importUSI,
  isCheckmate,
  listLegalMoves,
  listRuleViolations,
  parseUSIPV,
  positionFromSFEN,
  Record,
  RecordCursor,
} = api;

const HIRATE = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const KIF = "手合割：平手\n   1 ７六歩(77)\n   2 ３四歩(33)\n   3 ２六歩(27)\n";

test("importRecord は形式を判定して読み、形式を返す", () => {
  const detected = importRecord(KIF);
  assert.equal(detected.format, "KIF");
  assert.equal(detected.encoding, undefined);
  assert.equal(detected.record, detected.record);
  assert.equal(detected.record.nodes().length, 4);
  assert.deepEqual(detected.skippedLines, []);
  assert.equal(importRecord("position startpos moves 7g7f").format, "USI");
  assert.equal(importRecord(HIRATE).format, "SFEN");
});

test("importRecordBytes は文字コードを判定して読み、文字コードを返す", () => {
  const sjis = encodeRecordText(KIF, "Shift_JIS");
  assert.ok(sjis instanceof Uint8Array);
  const detected = importRecordBytes(sjis);
  assert.equal(detected.encoding, "Shift_JIS");
  assert.equal(detected.format, "KIF");
  assert.equal(api.exportKIF(detected.record), api.exportKIF(importKIF(KIF).record));
});

test("decodeRecordBytes と encodeRecordText は文字コードを往復する", () => {
  for (const encoding of ["UTF-8", "Shift_JIS", "EUC-JP"]) {
    const decoded = decodeRecordBytes(encodeRecordText(KIF, encoding));
    assert.deepEqual(decoded, { text: KIF, encoding }, encoding);
  }
  assert.equal(decodeRecordBytes(new Uint8Array([0xff, 0xfe, 0x00, 0xd8])), undefined);
  assert.throws(() => encodeRecordText("☗😀", "Shift_JIS"), Error);
});

test("読んだ棋譜のカーソルは開始局面にいて、引くたびに別の写し", () => {
  const imported = importKIF(KIF);
  const cursor = imported.cursor;
  assert.notEqual(imported.cursor, cursor);
  assert.equal(cursor.current, imported.record.first);
  cursor.goto(imported.record, 3);
  assert.equal(imported.cursor.current, imported.record.first);
});

test("positionFromSFEN は盤を Square.index の順に、持ち駒を飛から歩の順に返す", () => {
  const view = positionFromSFEN("8k/9/9/9/9/9/9/9/K8 b 2Pr 1");
  assert.equal(view.board.length, 81);
  assert.deepEqual(view.board[0], null);
  assert.deepEqual(view.board[8], { color: "white", type: "king" });
  assert.deepEqual(view.board[72], { color: "black", type: "king" });
  assert.deepEqual(
    view.blackHand.map(({ type }) => type),
    ["rook", "bishop", "gold", "silver", "knight", "lance", "pawn"],
  );
  assert.equal(view.blackHand.find(({ type }) => type === "pawn").count, 2);
  assert.equal(view.whiteHand.find(({ type }) => type === "rook").count, 1);
  assert.equal(view.color, "black");
  assert.equal(view.checked, false);
  assert.equal(positionFromSFEN("not a sfen"), undefined);
});

test("listLegalMoves・isCheckmate・listRuleViolations は局面の SFEN から引く", () => {
  assert.equal(listLegalMoves(HIRATE).length, 30);
  // 頭金の詰み。
  assert.equal(isCheckmate("4k4/4G4/4P4/9/9/9/9/9/4K4 w - 1"), true);
  assert.equal(isCheckmate(HIRATE), false);
  assert.deepEqual(listRuleViolations("4k4/9/9/9/9/9/4P4/4P4/4K4 b - 1"), [
    { type: "doublePawn", color: "black", file: 5, squares: [{ file: 5, rank: 7 }, { file: 5, rank: 8 }] },
  ]);
});

test("parseUSIPV は読めた手と、読めなかった手の文字列を返す", () => {
  const parsed = parseUSIPV(HIRATE, ["7g7f", "3c3d", "9z9z", "2g2f"]);
  assert.equal(parsed.moves.length, 2);
  assert.equal(parsed.invalid, "9z9z");
  assert.equal(parseUSIPV(HIRATE, ["7g7f"]).invalid, null);
});

test("位置で引く関数は、ノード・局面・手順・USI を返し、着かない位置は理由を返す", () => {
  const record = importKIF(KIF).record;
  const path = { ply: 2, selections: [] };
  const found = record.findNode(path);
  assert.equal(found.missing, null);
  assert.deepEqual(record.nodePath(found.reached), path);
  assert.equal(record.positionAt(path), record.nodeSfen(found.reached));
  assert.deepEqual(
    record.lineThrough(path).map((row) => row.displayText),
    ["開始局面", "☗７六歩", "☖３四歩", "☗２六歩"],
  );
  assert.equal(record.usiAt(path), "position startpos moves 7g7f 3c3d");
  assert.equal(record.usiAt(path, { allMoves: true }), "position startpos moves 7g7f 3c3d 2g2f");
  assert.deepEqual(record.findNode({ ply: 9, selections: [] }).missing, { type: "noMove", ply: 4 });
  assert.throws(() => record.positionAt({ ply: 9, selections: [] }), /4 手目の手が無い/);
  assert.throws(() => record.findNode({ ply: 1, selections: [{ ply: 3, branchIndex: 1 }] }), Error);
});

test("judgeGameOutcome は詰みと最大手数を返し、終局でなければ undefined", () => {
  const mated = importUSI("position sfen 4k4/9/4P4/9/9/9/9/9/4K4 b G 1 moves G*5b").record;
  const cursor = new RecordCursor(mated);
  assert.equal(cursor.judgeGameOutcome(), undefined);
  cursor.goto(mated, 1);
  assert.deepEqual(cursor.judgeGameOutcome(), { type: "checkmate", winner: "black" });
  assert.deepEqual(cursor.judgeGameOutcome({ maxMoves: 1 }), { type: "checkmate", winner: "black" });
  const short = importUSI("position startpos moves 7g7f").record;
  const atEnd = new RecordCursor(short);
  atEnd.goto(short, 1);
  assert.deepEqual(atEnd.judgeGameOutcome({ maxMoves: 1 }), { type: "maxMoves" });
});

test("対局者名は、見出しの約束にそろえてから引く（空の値は無い値）", () => {
  const metadata = { standard: [["blackName", ""], ["blackShortName", "先"]], custom: [] };
  assert.equal(api.getBlackPlayerName(metadata), "先");
  assert.equal(api.getWhitePlayerName(metadata), undefined);
});

test("merge と mergeIntoCurrentPosition は新しい版を返し、前の版を変えない", () => {
  const base = importUSI("position startpos moves 7g7f 3c3d").record;
  const other = importUSI("position startpos moves 2g2f 8c8d").record;
  const before = api.exportJKFString(base);
  const cursor = new RecordCursor(base);
  const merged = base.merge(cursor, other);
  assert.equal(api.exportJKFString(base), before);
  assert.equal(merged.record.nodes().length, 5);
  assert.equal(merged.successCount, 2);
  assert.equal(merged.skipCount, 0);
  assert.throws(() => base.merge(new RecordCursor(base), new Record("9/9/9/9/9/9/9/9/9 b - 1")), Error);
});

test("壊れた入力は例外で返り、同じインスタンスで次の呼び出しが成功する（要件 17）", () => {
  const { proxy: revoked, revoke } = Proxy.revocable({}, {});
  revoke();
  const throwingMove = {
    get from() {
      throw new Error("getter が投げた");
    },
  };
  const broken = [
    () => importKIF("手合割：平手\n1 ７七歩(76)\n"),
    () => api.importKI2("▲７七歩\n"),
    () => api.importCSA("PI\n+\n+7776XX\n"),
    () => api.importJKFString("{"),
    () => api.importJKF({ header: {}, moves: [{}], initial: { preset: "UNKNOWN" } }),
    () => importUSI("position startpos moves 5e5d"),
    () => api.importUSEN("~0", 0, 0),
    () => importRecordBytes(new Uint8Array([0xff, 0xfe, 0x00, 0xd8])),
    () => encodeRecordText("😀", "EUC-JP"),
    () => api.doMove("not a sfen", createMoveByUSI(HIRATE, "7g7f")),
    () => api.listLegalMoves("9/9/9 b - 1"),
    () => api.formatMove(HIRATE, { from: "nothing" }),
    () => api.exportKIF(importKIF(KIF).record, { returnCode: "\t" }),
    () => api.initialPositionTypeToSFEN("unknown"),
    () => new Record("broken sfen"),
    () => importKIF(KIF).record.setCustomData(importKIF(KIF).record.first, () => 1),
    () => api.doMove(HIRATE, createMoveByUSI(HIRATE, "7g7f"), revoked),
    () => api.formatMove(HIRATE, throwingMove),
    () => api.getBlackPlayerName(revoked),
    () => api.importJKF(throwingMove),
  ];
  // 長さだけが大きく、要素を読むと投げる配列。配列のまま受けると、長さの分のメモリを確保したまま返さない。
  const hugeThrowing = new Proxy([], {
    get(target, key) {
      if (key === "length") return 1e6;
      if (typeof key === "string" && /^\d+$/.test(key)) throw new Error("要素の getter が投げた");
      return Reflect.get(target, key);
    },
  });
  const memoryBefore = api.wasm.memory.buffer.byteLength;
  for (let round = 0; round < 300; round += 1) {
    assert.throws(() => api.formatPV(HIRATE, hugeThrowing), Error);
    assert.throws(() => parseUSIPV(HIRATE, hugeThrowing), Error);
  }
  // 長さの分を確保して返さないと、300 回で 1GB を超えて増える。
  assert.ok(api.wasm.memory.buffer.byteLength - memoryBefore < 16 * 1024 * 1024);
  assert.equal(api.formatPV(HIRATE, [createMoveByUSI(HIRATE, "7g7f")]), "▲７六歩");
  // JS の側で投げる値（取り消した Proxy、投げる getter）は、WASM のスタックが戻らないと千回ほどで止まる。
  for (let round = 0; round < 1000; round += 1) {
    for (const run of broken.slice(-4)) assert.throws(run, Error, run.toString());
  }
  for (const run of broken) {
    assert.throws(run, Error, run.toString());
    // 次の呼び出しが同じインスタンスで成功する。
    assert.equal(importKIF(KIF).record.nodes().length, 4, run.toString());
  }
  // 読み手の例外は tsshogi と同じ name・message・data と、行の番号を持つ。
  try {
    importKIF("手合割：平手\n1 ７七歩(76)\n");
    assert.fail("読めてしまった");
  } catch (error) {
    assert.ok(error instanceof Error);
    assert.equal(error.name, "InvalidMoveError");
    assert.equal(typeof error.data, "string");
    assert.equal(error.lineNumber, 2);
  }
});
