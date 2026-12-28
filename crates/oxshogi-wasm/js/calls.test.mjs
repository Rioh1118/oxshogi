// 呼び出しの期待値（data/expected/calls/）のうち、JavaScript に公開した関数を WASM で呼び、結果を比べる。
//
// 公開する名前は js-names.json で決める。期待値の読み方は、Rust の tests/calls/ と同じ。

import assert from "node:assert/strict";
import { test } from "node:test";
import * as api from "./load.mjs";
import {
  applyStep,
  EDIT_NAMES,
  errorOut,
  expectedModules,
  move,
  moveOrSpecial,
  moveOrSpecialOut,
  moveOut,
  jsNames,
  namesOfCall,
  nothing,
  numberArg,
  numberOut,
  observe,
  observeEdit,
  orUndefined,
  piece,
  readExpected,
  recordArg,
  REFUSALS,
  recordOut,
  returns,
  square,
  squareOut,
  subjectText,
} from "./expected.mjs";

const { Record, RecordCursor } = api;

// 読んだ棋譜か、エラーの内容を返す。読まなかった行は、期待値にないため比べない。
function imported(read) {
  try {
    return returns(recordOut(read().record));
  } catch (error) {
    return returns(errorOut(error));
  }
}

// 題材の一部を変えた文字列を作る。tests/calls/broken_records.rs の `broken_text` と同じ規則で、位置は文字で数える。
function brokenText(input) {
  if (typeof input === "string") return input;
  const chars = [...subjectText(input.subject)];
  for (const [at, removed, inserted] of input.edits) {
    chars.splice(at, removed, ...inserted);
  }
  return chars.join("");
}

const returnCode = (options) => (options?.returnCode ? options.returnCode : "\n");

const csaOptions = (options) => ({
  returnCode: returnCode(options),
  comment: options?.comment ?? "",
  v3: options?.v3 && {
    encoding: options.v3.encoding ?? "UTF-8",
    milliseconds: options.v3.milliseconds ?? false,
  },
});

// 持ち駒を、期待値の形（種類をキー、枚数を値とするオブジェクト）にする。
function handOut(counts) {
  const order = ["pawn", "lance", "knight", "silver", "gold", "bishop", "rook"];
  const byType = Object.fromEntries(counts.map(({ type, count }) => [type, count]));
  return Object.fromEntries(order.map((type) => [type, byType[type]]));
}

const editFrom = (json) => (typeof json[0] === "string" ? piece(json) : square(json));
const editTo = (json) => (typeof json === "string" ? json : square(json));
const positionChange = (json) => ({
  ...(json.move && { move: { from: editFrom(json.move.from), to: editTo(json.move.to) } }),
  ...(json.rotate && { rotate: square(json.rotate) }),
});

const view = (sfen) => api.positionFromSFEN(sfen);
const optional = (value, read) => (value === null || value === undefined ? undefined : read(value));

// `self.steps` の操作をした後の棋譜とカーソルで、`call` を呼ぶ。tests/calls/record.rs の `cursor_call` に対応する。
function cursorCall(call, self, args) {
  const state = { record: recordArg(self).record };
  state.cursor = new RecordCursor(state.record);
  for (const [step, ...stepArgs] of self.steps) {
    if (applyStep(state, step, stepArgs) === undefined) return undefined;
  }
  const { record, cursor } = state;
  const nodes = record.nodes();
  const index = (id) => {
    const at = nodes.findIndex((node) => node.id === id);
    return at < 0 ? null : at;
  };
  switch (call) {
    case "Record.current":
      return returns(index(cursor.current));
    case "Record.position":
      return returns(cursor.position);
    case "Record.sfen":
      return returns(cursor.sfen);
    case "Record.moves":
      return returns(cursor.moves(record).map((node) => index(node.id)));
    case "Record.movesBefore":
      return returns(cursor.movesBefore(record).map((node) => index(node.id)));
    case "Record.length":
      return returns(cursor.length(record));
    case "Record.branchBegin":
      return returns(index(cursor.branchBegin(record)));
    case "Record.usi":
      return returns(cursor.usi(record));
    case "Record.getUSI":
      return returns(cursor.getUSI(record, args[0]));
    case "Node.activeBranch":
      return returns(nodes.map((node) => cursor.isActiveBranch(record, node.id)));
    case "Record.repetition":
      return returns(cursor.repetition);
    case "Record.getRepetitionCount":
      return returns(cursor.getRepetitionCount(args[0]));
    case "Record.perpetualCheck":
      return returns(cursor.perpetualCheck ?? null);
    default: {
      if (!call.startsWith("Record.")) return undefined;
      const name = call.slice("Record.".length);
      const previous = state.record;
      const before = JSON.stringify(recordOut(previous));
      const outcome = applyStep(state, name, args);
      if (outcome === undefined) return undefined;
      if (!EDIT_NAMES.has(name)) return { ...outcome, after: observe(state) };
      // 要件 7: 編集しても、元の棋譜は変わらない。
      if (JSON.stringify(recordOut(previous)) !== before) return { "previous version changed": name };
      return { ...outcome, after: observeEdit(state) };
    }
  }
}

// 全部のノードについて、`read` の結果を期待値の順に返す。
function eachNode(self, read) {
  const { record, ids } = recordArg(self);
  return returns(ids.map((id) => read(record.node(id), record, ids)));
}

function setNode(self, args, write) {
  const { record, ids } = recordArg(self);
  return { ...nothing(), after: recordOut(write(record, ids[args[0]], args[1])) };
}

// 末端の手まで進み、期待値にある項目だけを返す。tests/calls/record.rs の `read_usi_json` に対応する。
function readUsi(data) {
  let record;
  try {
    record = api.importUSI(data).record;
  } catch (error) {
    return errorOut(error);
  }
  const cursor = new RecordCursor(record);
  // `wasm32` では `usize` が 32 ビット。
  cursor.goto(record, 2 ** 32 - 1);
  const everything = {
    resign: true,
    repDraw: true,
    draw: true,
    timeout: true,
    break: true,
    win: true,
    allMoves: true,
  };
  return {
    usi: cursor.getUSI(record, everything),
    sfen: cursor.sfen,
    ply: record.node(cursor.current).ply,
  };
}

const nodeIndex = (ids) => (id) => {
  const at = ids.indexOf(id);
  return at < 0 ? null : at;
};

// 期待値のファイルと呼び出しの名前ごとの、WASM の関数を呼ぶ処理。
//
// 結果は期待値の形（`{ returns }` か `{ undefined: true }`）にする。値を変える呼び出しでは `after` も加える。
export const CALLS = {
  kakinoki: {
    kakinokiToMetadataKey: (_, [key]) => orUndefined(api.kakinokiToMetadataKey(key)),
    metadataKeyToKakinoki: (_, [key]) => returns(api.metadataKeyToKakinoki(key)),
    importKIF: (_, [data]) => imported(() => api.importKIF(data)),
    importKI2: (_, [data]) => imported(() => api.importKI2(data)),
    formatKIFMove: (_, [played, options]) =>
      returns(
        api.formatKIFMove(move(played), {
          prev: optional(options?.prev, move),
          padding: options?.padding ?? false,
        }),
      ),
    exportKIF: (_, [record, options]) =>
      returns(
        api.exportKIF(recordArg(record).record, {
          returnCode: returnCode(options),
          comment: options?.comment ?? "",
        }),
      ),
    exportKI2: (_, [record, options]) =>
      returns(api.exportKI2(recordArg(record).record, { returnCode: returnCode(options) })),
    exportBOD: (_, [record, index, options]) => {
      const { record: built, ids } = recordArg(record);
      return returns(api.exportBOD(built, ids[index], returnCode(options)));
    },
  },
  csa: {
    importCSA: (_, [data]) => imported(() => api.importCSA(data)),
    formatCSAMove: (_, [played]) => returns(api.formatCSAMove(move(played))),
    exportCSA: (_, [record, options]) => {
      return returns(api.exportCSA(recordArg(record).record, csaOptions(options)));
    },
  },
  jkf: {
    exportJKF: (_, [record]) => returns(api.exportJKF(recordArg(record).record)),
    exportJKFString: (_, [record]) => returns(api.exportJKFString(recordArg(record).record)),
    // エラーの内容は比べない。
    importJKF: (_, [data]) => {
      try {
        return returns(recordOut(api.importJKF(JSON.parse(data))));
      } catch {
        return returns({ error: true });
      }
    },
    importJKFString: (_, [data]) => {
      try {
        return returns(recordOut(api.importJKFString(data)));
      } catch {
        return returns({ error: true });
      }
    },
  },
  detect: {
    detectRecordFormat: (_, [data]) =>
      returns(api.detectRecordFormat(typeof data === "string" ? data : subjectText(data.subject))),
  },
  "broken-records": {
    importKIF: (_, [data]) => imported(() => api.importKIF(brokenText(data))),
    importKI2: (_, [data]) => imported(() => api.importKI2(brokenText(data))),
    importCSA: (_, [data]) => imported(() => api.importCSA(brokenText(data))),
  },
  text: {
    pieceTypeToStringForBoard: (_, [type]) => returns(api.pieceTypeToStringForBoard(type)),
    formatSpecialMove: (_, [special, color]) =>
      returns(api.formatSpecialMove(special, optional(color, (c) => c))),
    formatMove: (_, [sfen, played, options]) =>
      returns(
        api.formatMove(sfen, move(played), {
          lastMove: optional(options?.lastMove, move),
          compatible: options?.compatible ?? false,
        }),
      ),
    formatPV: (_, [sfen, pv]) => returns(api.formatPV(sfen, pv.map(move))),
    parsePV: (_, [sfen, text]) => returns(api.parsePV(sfen, text).map(moveOut)),
    formatUSIPVMoves: (_, [sfen, usiMoves, options]) =>
      returns(
        api.formatUSIPVMoves(sfen, usiMoves, options && { ...options, lastMove: optional(options.lastMove, move) }),
      ),
    // WASM は読めなかった文字列だけを返すため、期待値と同じエラーの形にする。
    parseMoves: (_, [sfen, text, lastMove]) => {
      const parsed = api.parseMoves(sfen, text, optional(lastMove, move));
      const error =
        parsed.invalid === null
          ? null
          : { name: "InvalidMoveError", message: `Invalid move: ${parsed.invalid}`, data: parsed.invalid };
      return returns([parsed.moves.map(moveOut), error]);
    },
  },
  move: {
    "Move.usi": (self) => returns(api.formatUSIMove(move(self))),
  },
  position: {
    initialPositionTypeToSFEN: (_, [type]) => returns(api.initialPositionTypeToSFEN(type)),
    "Position.board": (self) => returns(view(self).sfen.split(" ")[0]),
    "Position.color": (self) => returns(view(self).color),
    "Position.blackHand": (self) => returns(handOut(view(self).blackHand)),
    "Position.whiteHand": (self) => returns(handOut(view(self).whiteHand)),
    "Position.hand": (self, [color]) =>
      returns(handOut(color === "black" ? view(self).blackHand : view(self).whiteHand)),
    "Position.checked": (self) => returns(view(self).checked),
    "Position.sfen": (self) => returns(view(self).sfen),
    "Position.createMove": (self, [from, to]) =>
      returns(
        optional(api.createMove(self, typeof from === "string" ? from : square(from), square(to)), moveOut) ??
          null,
      ),
    "Position.createMoveByUSI": (self, [usi]) =>
      returns(optional(api.createMoveByUSI(self, usi), moveOut) ?? null),
    "Position.listAttackers": (self, [to]) => returns(api.listAttackers(self, square(to)).map(squareOut)),
    "Position.listAttackersByPiece": (self, [to, by]) =>
      returns(api.listAttackersByPiece(self, square(to), piece(by)).map(squareOut)),
    "Position.isPawnDropMate": (self, [played]) => returns(api.isPawnDropMate(self, move(played))),
    "Position.isValidMove": (self, [played]) => returns(api.isValidMove(self, move(played))),
    "Position.doMove": (self, [played, options]) => {
      const done = api.doMove(self, move(played), {
        ignoreValidation: options?.ignoreValidation === true,
      });
      return { returns: done !== undefined, after: done ?? self };
    },
    "Position.isValidEditing": (self, [from, to]) =>
      returns(api.isValidEditing(self, editFrom(from), editTo(to))),
    "Position.edit": (self, [change]) => {
      const edited = api.editPosition(self, positionChange(change));
      return { returns: edited !== undefined, after: edited ?? self };
    },
    "static Position.isValidSFEN": (_, [sfen]) => returns(api.isValidSFEN(sfen)),
    "static Position.newBySFEN": (_, [sfen]) => returns(view(sfen)?.sfen ?? null),
    "Position.constructor": () => returns(view(api.initialPositionTypeToSFEN("standard")).sfen),
    "Position.resetBySFEN": (self, [sfen]) => {
      const reset = view(sfen);
      return { returns: reset !== undefined, after: reset?.sfen ?? self };
    },
    countJishogiPoint: (_, [sfen, color]) => returns(api.countJishogiPoint(sfen, color)),
    countJishogiDeclarationPoint: (_, [sfen, color]) =>
      returns(api.countJishogiDeclarationPoint(sfen, color)),
    judgeJishogiDeclaration: (_, [rule, sfen, color]) =>
      returns(api.judgeJishogiDeclaration(rule, sfen, color)),
  },
  record: {
    getBlackPlayerName: (_, [metadata]) => orUndefined(api.getBlackPlayerName(metadata)),
    getWhitePlayerName: (_, [metadata]) => orUndefined(api.getWhitePlayerName(metadata)),
    getBlackPlayerNamePreferShort: (_, [metadata]) =>
      orUndefined(api.getBlackPlayerNamePreferShort(metadata)),
    getWhitePlayerNamePreferShort: (_, [metadata]) =>
      orUndefined(api.getWhitePlayerNamePreferShort(metadata)),
    getNextColorFromUSI: (_, [usi]) => returns(api.getNextColorFromUSI(usi)),
    "static Record.newByUSI": (_, [usi]) => returns(readUsi(usi)),
    "Record.constructor": (_, args) => returns(recordOut(args.length ? new Record(args[0]) : new Record())),
    "Record.metadata": (self) => returns(recordArg(self).record.metadata),
    "set Record.metadata": (self, [metadata]) => ({
      ...nothing(),
      after: recordOut(recordArg(self).record.setMetadata(metadata)),
    }),
    "Record.initialPosition": (self) => returns(recordArg(self).record.initialSfen),
    "Record.first": (self) => {
      const { record, ids } = recordArg(self);
      return returns(nodeIndex(ids)(record.first));
    },
    "Record.clear": (self, args) => ({
      ...nothing(),
      after: recordOut(recordArg(self).record.clear(args[0])),
    }),
    "Record.bookmarks": (self) => returns(recordArg(self).record.bookmarks),
    "Record.forEach": (self) => {
      const { record, ids } = recordArg(self);
      return returns(record.nodes().map((node) => nodeIndex(ids)(node.id)));
    },
    "Node.prev": (self) => eachNode(self, (node, _, ids) => nodeIndex(ids)(node.prev)),
    "Node.next": (self) => eachNode(self, (node, _, ids) => nodeIndex(ids)(node.next)),
    "Node.branch": (self) => eachNode(self, (node, _, ids) => nodeIndex(ids)(node.branch)),
    "Node.comment": (self) => eachNode(self, (node) => node.comment),
    "set Node.comment": (self, args) => setNode(self, args, (r, id, value) => r.setComment(id, value)),
    "Node.bookmark": (self) => eachNode(self, (node) => node.bookmark),
    "set Node.bookmark": (self, args) => setNode(self, args, (r, id, value) => r.setBookmark(id, value)),
    "Node.customData": (self) => eachNode(self, (node) => (node.customData === undefined ? { undefined: true } : node.customData)),
    "set Node.customData": (self, args) =>
      setNode(self, args, (r, id, value) => r.setCustomData(id, value)),
    "Node.setElapsedMs": (self, [at, elapsedMs]) => {
      const { record, ids } = recordArg(self);
      const changed = record.setElapsedMs(ids[at], numberArg(elapsedMs));
      const after = recordOut(changed);
      after.totalElapsedMs = changed.nodes().map((node) => numberOut(node.totalElapsedMs));
      return { ...nothing(), after };
    },
    "Node.ply": (self) => eachNode(self, (node) => node.ply),
    "Node.branchIndex": (self) => eachNode(self, (node) => node.branchIndex),
    "Node.nextColor": (self) => eachNode(self, (node) => node.nextColor),
    "Node.move": (self) => eachNode(self, (node) => ("from" in node.move ? moveOut(node.move) : node.move)),
    "Node.isCheck": (self) => eachNode(self, (node) => node.isCheck),
    "Node.sfen": (self) => eachNode(self, (node, record) => record.nodeSfen(node.id)),
    "Node.displayText": (self) => eachNode(self, (node, record) => record.nodeDisplayText(node.id)),
    "Node.timeText": (self) => eachNode(self, (node) => node.timeText),
    "Node.hasBranch": (self) => eachNode(self, (node) => node.hasBranch),
    "Node.isFirstBranch": (self) => eachNode(self, (node) => node.isFirstBranch),
    "Node.isLastMove": (self) => eachNode(self, (node) => node.isLastMove),
    "Node.elapsedMs": (self) => eachNode(self, (node) => numberOut(node.elapsedMs)),
    "Node.totalElapsedMs": (self) => eachNode(self, (node) => numberOut(node.totalElapsedMs)),
  },
};

function stepped(self) {
  const state = { record: recordArg(self).record };
  state.cursor = new RecordCursor(state.record);
  for (const [step, ...stepArgs] of self.steps) {
    if (applyStep(state, step, stepArgs) === undefined) throw new Error(`知らない操作 ${step}`);
  }
  return state;
}

const observeWithTree = (state) => ({ ...observe(state), tree: recordOut(state.record).tree });

// `RecordMergeError::InitialPositionMismatch` の文。期待値では `false` になる。
const MERGE_MISMATCH = "開始局面が違う棋譜は合流できない";

CALLS["record-merge"] = {
  "Record.merge": (self, [other]) => {
    const state = stepped(self);
    let merged;
    try {
      state.record = state.record.merge(state.cursor, recordArg(other).record).record;
      merged = true;
    } catch (error) {
      merged = error.message === MERGE_MISMATCH ? false : { "merge failed": error.message };
    }
    return { returns: merged, after: observeWithTree(state) };
  },
  "Record.mergeIntoCurrentPosition": (self, [other, option]) => {
    const state = stepped(self);
    let counts;
    try {
      const merged = state.record.mergeIntoCurrentPosition(state.cursor, recordArg(other).record, {
        ignoreValidation: option?.ignoreValidation === true,
      });
      state.record = merged.record;
      counts = { successCount: merged.successCount, skipCount: merged.skipCount };
    } catch (error) {
      counts = { "merge failed": error.message };
    }
    return { returns: counts, after: observeWithTree(state) };
  },
  "Record.getSubtree": (self) => {
    const state = stepped(self);
    const subtree = state.cursor.getSubtree(state.record);
    return returns(observeWithTree({ record: subtree.record, cursor: subtree.cursor }));
  },
};

CALLS["record-usen"] = {
  "Record.usen": (self) => {
    const state = stepped(self);
    const [usen, branchIndex] = state.cursor.usen(state.record);
    return returns([usen, branchIndex]);
  },
  "static Record.newByUSEN": (_, [usen, branchIndex, ply]) => {
    let imported;
    try {
      imported = api.importUSEN(usen, branchIndex, ply);
    } catch (error) {
      return returns({ name: error.name, message: error.message });
    }
    const { record, cursor } = imported;
    const observed = { cursor: observe({ record, cursor }) };
    if (branchIndex === 0 && ply === 0) {
      const nodes = record.nodes();
      const index = (id) => nodes.findIndex((node) => node.id === id);
      observed.tree = {
        initialPosition: record.initialSfen,
        nodes: nodes.slice(1).map((node) => [index(node.prev), moveOrSpecialOut(node.move)]),
      };
    }
    return returns(observed);
  },
};

// `this` に `steps` があれば、`cursorCall` で呼ぶ。
const CURSOR_CALLS = new Set([
  "Record.current",
  "Record.position",
  "Record.sfen",
  "Record.moves",
  "Record.movesBefore",
  "Record.length",
  "Record.branchBegin",
  "Record.usi",
  "Record.getUSI",
  "Node.activeBranch",
  "Record.repetition",
  "Record.getRepetitionCount",
  "Record.perpetualCheck",
  ...Object.keys(REFUSALS).map((name) => `Record.${name}`),
  ...[
    "goBack",
    "goForward",
    "goto",
    "gotoNode",
    "switchBranchByIndex",
    "_switchBranchByIndex",
    "resetAllBranchSelection",
    "jumpToBookmark",
  ].map((name) => `Record.${name}`),
]);

// 期待値の呼び出しを WASM で行う。JavaScript に公開していない名前なら `undefined` を返す。
export function callWithWasm(module, call, entry) {
  const self = entry.this;
  const args = entry.args ?? [];
  if (module === "record" && self?.steps !== undefined) {
    return CURSOR_CALLS.has(call) ? cursorCall(call, self, args) : undefined;
  }
  return CALLS[module]?.[call]?.(self, args);
}

// 期待値の1つのファイルを調べ、結果が異なる呼び出しと、呼び出した数を返す。
export function differences(file) {
  const found = [];
  let made = 0;
  for (const [call, entries] of Object.entries(file.calls)) {
    for (const entry of entries) {
      const { this: _, args: __, ...expected } = entry;
      let actual;
      try {
        actual = callWithWasm(file.module, call, entry);
      } catch (error) {
        actual = { threw: `${error.name}: ${error.message}` };
      }
      if (actual === undefined) continue;
      made += 1;
      try {
        assert.deepStrictEqual(actual, expected);
      } catch {
        found.push(
          `${call} this=${JSON.stringify(entry.this)?.slice(0, 200)} args=${JSON.stringify(entry.args)?.slice(0, 200)}: ` +
            `期待値 ${JSON.stringify(expected).slice(0, 400)}, WASM ${JSON.stringify(actual).slice(0, 400)}`,
        );
      }
    }
  }
  return { found, made };
}

test("JS に出した関数の呼び出しが全部期待値と同じ", (t) => {
  const modules = expectedModules();
  // 期待値を読めずに 0 件になっても、テストが通るのを防ぐ。
  assert.ok(modules.length >= 19, String(modules.length));
  let total = 0;
  const failures = [];
  for (const file of modules) {
    const { found, made } = differences(file);
    total += made;
    t.diagnostic(`${file.module}: ${made} 件`);
    if (found.length > 0) {
      failures.push(`${file.module}: 期待値と ${found.length} 件違う。先頭の 10 件:\n${found.slice(0, 10).join("\n")}`);
    }
  }
  t.diagnostic(`流した呼び出し ${total} 件`);
  assert.deepEqual(failures, []);
});

// 型だけの名前なら偽を返す。型は、他の呼び出しの引数と結果で比べる。
const callable = (name) => typeof api[name.split(".")[0]] === "function";

// 公開している名前のうち、1度も呼び出さないものを返す。
function callsNotMade(modules, rows) {
  const exposed = new Set(
    rows.filter((row) => Array.isArray(row.js) && row.js.some(callable)).map((row) => row.name),
  );
  return modules.flatMap((file) =>
    Object.entries(file.calls)
      .filter(([call]) => namesOfCall(call).some((name) => exposed.has(name)))
      .filter(([call, entries]) => entries.every((entry) => callWithWasm(file.module, call, entry) === undefined))
      .map(([call]) => `${file.module}: ${call}`),
  );
}

test("JS に出す名前の呼び出しを全部流す", () => {
  assert.deepEqual(callsNotMade(expectedModules(), jsNames().names), []);
});

test("JS に出す名前に変えた行の呼び出しを流していなければ見つかる", () => {
  const rows = jsNames().names.map((row) => (row.name === "reverseColor" ? { ...row, js: ["formatMove"] } : row));
  assert.deepEqual(
    callsNotMade(
      expectedModules().filter((file) => file.module === "color"),
      rows,
    ),
    ["color: reverseColor"],
  );
});

test("期待値を1つ変えると違いになる", () => {
  const file = readExpected("calls/position.json");
  file.calls = { "Position.doMove": [structuredClone(file.calls["Position.doMove"][0])] };
  const entry = file.calls["Position.doMove"][0];
  entry.after = entry.after.includes(" b ") ? entry.after.replace(" b ", " w ") : entry.after.replace(" w ", " b ");
  assert.equal(differences(file).found.length, 1);
});

test("崩した題材の崩し方を外すと違いになる", () => {
  const file = readExpected("calls/broken-records.json");
  const entry = file.calls.importKIF.find(
    (candidate) => candidate.args[0].subject !== undefined && candidate.returns.tree === undefined,
  );
  file.calls = { importKIF: [{ ...entry, args: [{ ...entry.args[0], edits: [] }] }] };
  assert.equal(differences(file).found.length, 1);
});

test("編集の後の観測を変えると違いになる", () => {
  const file = readExpected("calls/record.json");
  const entry = structuredClone(file.calls["Record.append"][0]);
  entry.after.current += 1;
  file.calls = { "Record.append": [entry] };
  assert.equal(differences(file).found.length, 1);
});
