// 境目の差分テストの共通部分。Rust の差分テスト（crates/oxshogi/tests/）と同じ正解を読み、同じ形に直して比べる。
// 正解の書き方（升は [筋, 段]、駒は [手番, 種類]、棋譜は { tree } か { record: 題材 }）は
// crates/oxshogi/tests/tsshogi_calls/codec.rs と同じ。

import { readdirSync, readFileSync, statSync } from "node:fs";
import { exportJKFString, Record } from "./load.mjs";

const dataDir = new URL("../../oxshogi/data/", import.meta.url);

export function readData(relative) {
  return JSON.parse(readFileSync(new URL(relative, dataDir), "utf8"));
}

// 題材のバイト列を、正解を書き出すスクリプトと同じ規則で文字列にする（tests/support/subject_text.rs）。
// UTF-8 として読めれば UTF-8（先頭の BOM を除く）、読めなければ Shift_JIS。
export function subjectText(input) {
  const bytes = readFileSync(new URL(`tests/${input}`, dataDir));
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("shift_jis").decode(bytes);
  }
}

// 題材を tsshogi で読んだ正解（data/tsshogi/<題材>.json）の全部。題材の名前の順。
export function subjectGoldens() {
  const root = new URL("tsshogi/", dataDir);
  const found = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = new URL(name, dir);
      if (statSync(path).isDirectory()) walk(new URL(`${name}/`, dir));
      else if (name.endsWith(".json")) found.push(JSON.parse(readFileSync(path, "utf8")));
    }
  };
  walk(root);
  return found.sort((a, b) => (a.input < b.input ? -1 : 1));
}

let subjectTrees;
function subjectTree(name) {
  subjectTrees ??= new Map(subjectGoldens().map((golden) => [golden.input, golden]));
  const golden = subjectTrees.get(name);
  if (!golden) throw new Error(`題材が無い: ${name}`);
  return golden;
}

// 値の変換。正解の形 → JS の API の形。
export const square = ([file, rank]) => ({ file, rank });
export const squareOut = (s) => [s.file, s.rank];
export const piece = ([color, type]) => ({ color, type });
export const move = (m) => ({
  ...m,
  from: typeof m.from === "string" ? m.from : square(m.from),
  to: square(m.to),
});
export const moveOut = (m) => ({
  from: typeof m.from === "string" ? m.from : squareOut(m.from),
  to: squareOut(m.to),
  promote: m.promote,
  color: m.color,
  pieceType: m.pieceType,
  capturedPieceType: m.capturedPieceType,
});
// 指し手は from を持ち、特殊な指し手は持たない。
export const moveOrSpecial = (m) => ("from" in m ? move(m) : m);
export const moveOrSpecialOut = (m) => ("from" in m ? moveOut(m) : m);

// 有限でない数は { number } と書かれる（tools/tsshogi/encode.mjs）。
export function numberArg(value) {
  return typeof value === "object" && value !== null ? Number(value.number) : value;
}
export function numberOut(value) {
  return Number.isFinite(value) ? value : { number: String(value) };
}

export const returns = (value) => ({ returns: value });
export const nothing = () => ({ undefined: true });
export const orUndefined = (value) => (value === undefined ? nothing() : returns(value));

// 正解が UTF-16 の単位の並び（{ utf16: [...] }）で書いた文字列を、片割れのサロゲートを U+FFFD に替えた文字列にする。
// DIFF-024: Rust の文字列は片割れのサロゲートを持てない。
export function replaceLoneSurrogates(value) {
  if (Array.isArray(value)) return value.map(replaceLoneSurrogates);
  if (value === null || typeof value !== "object") return value;
  const keys = Object.keys(value);
  if (keys.length === 1 && keys[0] === "utf16" && Array.isArray(value.utf16)) {
    return String.fromCharCode(...value.utf16).toWellFormed();
  }
  return Object.fromEntries(keys.map((key) => [key, replaceLoneSurrogates(value[key])]));
}

// 正解の棋譜の引数から版を組む。ノードの添字（正解の並び）ごとの NodeId も返す。
// Rust の record_arg と同じく、手は確かめずに足す。
export function recordArg(json) {
  const tree = json.record !== undefined ? subjectTree(json.record) : json.tree;
  return recordFromTree(tree);
}

export function recordFromTree(tree) {
  let record = new Record(tree.initialPosition).setMetadata(tree.metadata);
  const ids = [];
  for (const node of tree.nodes) {
    let id;
    if (node.prev === null) {
      id = record.first;
    } else {
      const appended = record.appendAfter(ids[node.prev], moveOrSpecial(node.move), {
        ignoreValidation: true,
      });
      if (!appended) throw new Error(`足せない手: ${JSON.stringify(node.move)}`);
      record = appended.record;
      id = appended.node;
    }
    if (node.comment !== undefined) record = record.setComment(id, node.comment);
    if (node.bookmark !== undefined) record = record.setBookmark(id, node.bookmark);
    if (node.elapsedMs !== undefined) record = record.setElapsedMs(id, numberArg(node.elapsedMs));
    if (node.customData !== undefined) record = record.setCustomData(id, node.customData);
    ids.push(id);
  }
  return { record, ids };
}

// 版を、正解と同じ形 { tree } で書く。ノードは版の nodes の順（tsshogi の forEach の順）。
export function recordOut(record) {
  const nodes = record.nodes();
  const index = new Map(nodes.map((node, at) => [node.id, at]));
  return {
    tree: {
      initialPosition: record.initialSfen,
      metadata: record.metadata,
      nodes: nodes.map((node) => {
        const written = {
          prev: node.prev === null ? null : index.get(node.prev),
          move: moveOrSpecialOut(node.move),
        };
        if (node.comment !== "") written.comment = node.comment;
        if (node.bookmark !== "") written.bookmark = node.bookmark;
        if (node.elapsedMs !== 0) written.elapsedMs = numberOut(node.elapsedMs);
        if (node.customData !== undefined) written.customData = node.customData;
        return written;
      }),
    },
  };
}

// 投げられた Error を、正解のエラーの形にする。
export const errorOut = (error) => ({ name: error.name, message: error.message, data: error.data });

// JKF を値で比べ、違いを（配列の添字を [] にまとめた場所, 種類）で数える。tests/tsshogi_diff.rs の json_differences。
export function jsonDifferences(tsshogi, written, path = "", found = []) {
  const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
  if (isObject(tsshogi) && isObject(written)) {
    const keys = [...new Set([...Object.keys(tsshogi), ...Object.keys(written)])].sort();
    for (const key of keys) {
      const child = `${path}.${key}`;
      const inLeft = key in tsshogi;
      const inRight = key in written;
      if (inLeft && inRight) jsonDifferences(tsshogi[key], written[key], child, found);
      else if (inLeft) found.push([child, "onlyTsshogi"]);
      else found.push([child, "onlyRust"]);
    }
  } else if (Array.isArray(tsshogi) && Array.isArray(written)) {
    const child = `${path}[]`;
    for (let at = 0; at < Math.max(tsshogi.length, written.length); at++) {
      if (at < tsshogi.length && at < written.length) {
        jsonDifferences(tsshogi[at], written[at], child, found);
      } else found.push([child, at < tsshogi.length ? "onlyTsshogi" : "onlyRust"]);
    }
  } else if (JSON.stringify(tsshogi) !== JSON.stringify(written)) {
    found.push([path, "value"]);
  }
  return found;
}

// 許す違いの一覧（data/tsshogi-allowed-differences.json）。Rust の差分テストと同じファイル。
export function allowedDifferences(withReaderOnly) {
  return readData("tsshogi-allowed-differences.json").differences.filter(
    (entry) => withReaderOnly || !entry.readerOnly,
  );
}

// 題材 input の違い found を、許す組と突き合わせる。組に無い違いと、違いの出なかった組を返す。
export function unexplained(input, found, allowed) {
  const forInput = allowed.filter((entry) => entry.subject === input);
  const problems = [];
  const keys = [...new Set(found.map(([path, kind]) => `${kind} ${path}`))];
  for (const key of keys) {
    if (!forInput.some((entry) => `${entry.kind} ${entry.path}` === key)) {
      problems.push(`${input}: 一覧に無い違い ${key}`);
    }
  }
  for (const entry of forInput) {
    if (!keys.includes(`${entry.kind} ${entry.path}`)) {
      problems.push(`${input}: ${entry.id} で許した ${entry.kind} ${entry.path} に違いが出ない`);
    }
  }
  return problems;
}

// 編集が断られた理由の文（RecordEditError の Display）。tsshogi が偽を返す所で、この文の例外なら false と書く。
export const REFUSALS = {
  append: "その局面で指せない手",
  swapWithNextBranch: "次の分岐が無い",
  swapWithPreviousBranch: "前の分岐が無い",
  removeCurrentMove: "次の手が無い",
  removeNextMove: "次の手が無い",
};

// 今の手の操作と編集を1つ行う（tests/tsshogi_calls/record.rs の apply_step）。版は state.record を差し替える。
export function applyStep(state, name, args) {
  const { cursor } = state;
  const arg = args[0];
  const current = cursor.current;
  const edit = (run) => {
    try {
      state.record = run(state.record);
      return returns(true);
    } catch (error) {
      return error.message === REFUSALS[name] ? returns(false) : { "edit failed": error.message };
    }
  };
  switch (name) {
    case "goBack":
      return returns(cursor.goBack(state.record));
    case "goForward":
      return returns(cursor.goForward(state.record));
    case "goto": {
      const reached = cursor.goto(state.record, arg);
      const at = state.record.node(cursor.current).ply;
      return reached === (at === arg) ? nothing() : { "goto returned": reached, ply: at };
    }
    case "gotoNode": {
      const target = arg.otherRecord ? new Record().first : state.record.nodes()[arg].id;
      return returns(cursor.gotoNode(state.record, target));
    }
    case "switchBranchByIndex":
    case "_switchBranchByIndex":
      return returns(cursor.switchBranchByIndex(state.record, arg));
    case "resetAllBranchSelection":
      return cursor.resetAllBranchSelection(state.record)
        ? nothing()
        : { "resetAllBranchSelection returned": false };
    case "jumpToBookmark":
      return returns(cursor.jumpToBookmark(state.record, arg));
    case "append":
      return edit((record) =>
        record.append(cursor, moveOrSpecial(arg), { ignoreValidation: args[1]?.ignoreValidation === true }),
      );
    case "swapWithNextBranch":
      return edit((record) => record.swapWithNextBranch(current, cursor));
    case "swapWithPreviousBranch":
      return edit((record) => record.swapWithPreviousBranch(current, cursor));
    case "removeCurrentMove":
      return edit((record) => record.removeCurrentMove(cursor));
    case "removeNextMove":
      return edit((record) => record.removeNextMove(current));
    case "setBookmark":
      state.record = state.record.setBookmark(current, arg);
      return nothing();
    case "setComment":
      state.record = state.record.setComment(current, arg);
      return nothing();
    case "setElapsedMs":
      state.record = state.record.setElapsedMs(current, arg);
      return nothing();
    default:
      return undefined;
  }
}

export const EDIT_NAMES = new Set(Object.keys(REFUSALS));

// 操作の後に今の手から引く値（record.rs の observe）。
export function observe({ cursor, record }) {
  const nodes = record.nodes();
  const index = (id) => nodes.findIndex((node) => node.id === id);
  const moves = cursor.moves(record);
  return {
    current: index(cursor.current),
    sfen: cursor.sfen,
    moves: moves.length,
    movesLast: index(moves.at(-1).id),
    movesBefore: cursor.movesBefore(record).length,
    length: cursor.length(record),
    branchBegin: index(cursor.branchBegin(record)),
    activeBranch: nodes.flatMap((node, at) =>
      cursor.isActiveBranch(record, node.id) !== node.isFirstBranch ? [at] : [],
    ),
  };
}

// 編集の後に引く値（record.rs の observe_edit）。
export function observeEdit(state) {
  const observed = observe(state);
  const current = state.record.node(state.cursor.current);
  if (current) {
    observed.isCheck = current.isCheck;
    observed.nextColor = current.nextColor;
  }
  observed.usi = state.cursor.usi(state.record);
  observed.jkf = exportJKFString(state.record);
  return observed;
}

// docs/parity.md の表の行の、tsshogi の名前と JS の名前の列。JS の名前の列は、出す名前の並びか、出さない理由の文字列。
// 列の形は tools/repo-check の tests/parity.rs が見る。
export function parityRows() {
  const text = readFileSync(new URL("../../../docs/parity.md", import.meta.url), "utf8");
  const rows = [];
  let columns;
  for (const line of text.split("\n")) {
    if (!line.startsWith("|")) {
      columns = undefined;
      continue;
    }
    const cells = line.slice(1, -1).split("|").map((cell) => cell.trim());
    if (columns === undefined) {
      columns = cells;
      continue;
    }
    const at = (title) => cells[columns.indexOf(title)];
    if (!columns.includes("JS の名前") || !at("tsshogi の名前")?.startsWith("`")) continue;
    const js = at("JS の名前");
    rows.push({
      name: at("tsshogi の名前").replaceAll("`", ""),
      js: js.startsWith("出さない") ? js : [...js.matchAll(/`([^`]+)`/g)].map((match) => match[1]),
    });
  }
  return rows;
}

// 正解の呼び出しの名前が当たる表の行の名前（tools/repo-check の names_of_call と同じ読み方）。
export function namesOfCall(call) {
  const name = call.replace(/^set /, "").replace(/\(.*\)$/, "");
  return name.endsWith(".constructor") ? [name, name.slice(0, -".constructor".length)] : [name];
}
