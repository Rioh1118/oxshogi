// 版のオブジェクト（`Record`）とカーソル（`RecordCursor`）の、JS との境目の約束（#19、docs/decisions.md の 1）。
import assert from "node:assert/strict";
import { test } from "node:test";
import { Record, RecordCursor, formatPV, importCSA, importJKFString, importKI2, importKIF } from "./load.mjs";
import { subjectExpectations, subjectText } from "./expected.mjs";

const pawn76 = { from: { file: 7, rank: 7 }, to: { file: 7, rank: 6 }, promote: false, color: "black", pieceType: "pawn" };
const pawn34 = { from: { file: 3, rank: 3 }, to: { file: 3, rank: 4 }, promote: false, color: "white", pieceType: "pawn" };
const pawn26 = { from: { file: 2, rank: 7 }, to: { file: 2, rank: 6 }, promote: false, color: "black", pieceType: "pawn" };
const pawn84 = { from: { file: 8, rank: 3 }, to: { file: 8, rank: 4 }, promote: false, color: "white", pieceType: "pawn" };

// 編集の前後で、前の版の全部のノードと見出しが同じか。
function snapshot(record) {
  return JSON.stringify({ metadata: record.metadata, nodes: record.nodes(), initial: record.initialSfen });
}

test("編集の関数は新しい版のオブジェクトを返し、前の版の中身は変わらない", () => {
  const empty = new Record();
  const cursor = new RecordCursor(empty);
  const before = snapshot(empty);
  const first = empty.append(cursor, pawn76);
  assert.notEqual(first, empty);
  assert.equal(snapshot(empty), before);
  assert.equal(first.nodes().length, 2);

  const frozen = snapshot(first);
  const moved = first.append(cursor, pawn34);
  const commented = moved.setComment(cursor.current, "コメント");
  const bookmarked = commented.setBookmark(cursor.current, "しおり");
  const timed = bookmarked.setElapsedMs(cursor.current, 1500);
  const custom = timed.setCustomData(cursor.current, { score: 120 });
  const titled = custom.setMetadata({ standard: [["title", "題"]], custom: [["独自", "値"]] });
  const removed = titled.removeNextMove(titled.first);
  const cleared = removed.clear("9/9/9/9/9/9/9/9/9 b - 1");
  assert.equal(snapshot(first), frozen);
  assert.equal(moved.node(cursor.current).comment, "");
  assert.equal(commented.node(cursor.current).comment, "コメント");
  assert.equal(bookmarked.node(cursor.current).bookmark, "しおり");
  assert.equal(timed.node(cursor.current).elapsedMs, 1500);
  assert.deepEqual(custom.node(cursor.current).customData, { score: 120 });
  assert.deepEqual(titled.metadata, { standard: [["title", "題"]], custom: [["独自", "値"]] });
  assert.equal(removed.nodes().length, 1);
  assert.equal(cleared.initialSfen, "9/9/9/9/9/9/9/9/9 b - 1");
  assert.equal(titled.nodes().length, 3);
});

test("同じ版のオブジェクトは同一性で比べられ、別に作った版は同じ中身でも別のもの", () => {
  const record = new Record();
  const held = record;
  assert.equal(held, record);
  assert.notEqual(new Record(), record);
  const appended = record.appendAfter(record.first, pawn76);
  assert.equal(appended.record, appended.record);
  assert.notEqual(appended.record, record);
});

test("分岐の並べ替えはカーソルを同じノードに残し、今の手の消去はカーソルを1つ前へ動かし、前の版を変えない", () => {
  let record = new Record();
  const cursor = new RecordCursor(record);
  record = record.append(cursor, pawn76);
  cursor.goBack(record);
  record = record.append(cursor, pawn26);
  const second = cursor.current;
  assert.equal(record.node(second).branchIndex, 1);

  const beforeSwap = snapshot(record);
  const swapped = record.swapWithPreviousBranch(second, cursor);
  assert.equal(snapshot(record), beforeSwap);
  assert.equal(swapped.node(second).branchIndex, 0);
  assert.equal(cursor.current, second);

  const removed = swapped.removeCurrentMove(cursor);
  assert.equal(cursor.current, removed.first);
  assert.equal(removed.nodes().length, 2);
  assert.equal(swapped.nodes().length, 3);
});

// 開始局面 ─ ７六歩 ─ ３四歩 ─ ２二角成 ─ 同　銀 ─ 投了
//          │       │       ├ ２六歩 ─ ８四歩
//          │       │       └ 中断
//          │       └ ８四歩
//          └ ２六歩
const BRANCHED_KIF = `手合割：平手
   1 ７六歩(77)
   2 ３四歩(33)
   3 ２二角成(88)
   4 同　銀(31)
   5 投了

変化：3手
   3 ２六歩(27)
   4 ８四歩(83)

変化：3手
   3 中断

変化：2手
   2 ８四歩(83)

変化：1手
   1 ２六歩(27)
`;

// 手数ごとの、木の順のノード。
function nodesAtPly(record, ply) {
  return record.nodes().filter((node) => node.ply === ply);
}

// ノードの兄弟を、最初の分岐から順に、兄弟ごとに nodeSfen と nodeDisplayText を呼んで作った行。開始局面のノードはそれ1つ。
function branchesByNode(record, node) {
  const siblings = [];
  let at = node.prev === undefined || node.prev === null ? node.id : record.node(node.prev).next;
  while (at !== undefined && at !== null) {
    siblings.push(at);
    at = node.ply === 0 ? undefined : record.node(at).branch;
  }
  return siblings.map((id) => ({ id, sfen: record.nodeSfen(id), displayText: record.nodeDisplayText(id) }));
}

const rowsOf = (rows) => rows.map((row) => ({ id: row.node.id, sfen: row.sfen, displayText: row.displayText }));

test("removeNode はノードとその後ろの手を消した新しい版を返し、カーソルを動かさず、前の版を変えない", () => {
  const record = importKIF(BRANCHED_KIF).record;
  const before = snapshot(record);
  const cursor = new RecordCursor(record);
  cursor.goto(record, 4);
  const current = cursor.current;
  const [main3, side3, interrupted] = nodesAtPly(record, 3);

  const removed = record.removeNode(main3.id);
  assert.notEqual(removed, record);
  assert.equal(snapshot(record), before);
  assert.equal(cursor.current, current);
  assert.equal(removed.node(main3.id), undefined);
  assert.equal(removed.node(current), undefined);
  assert.equal(removed.node(side3.id).branchIndex, 0);
  assert.equal(removed.node(interrupted.id).branchIndex, 1);
  assert.equal(removed.nodes().length, record.nodes().length - 3);

  const branch = record.removeNode(side3.id);
  assert.deepEqual(
    nodesAtPly(branch, 3).map((node) => node.id),
    [main3.id, interrupted.id],
  );
  const last = nodesAtPly(record, 5)[0];
  assert.equal(record.removeNode(last.id).nodes().length, record.nodes().length - 1);
});

test("removeNode に開始局面のノードを渡すと次の手を全部消し、無いノードと手の無い開始局面は例外", () => {
  const record = importKIF(BRANCHED_KIF).record;
  const cleared = record.removeNode(record.first);
  assert.equal(cleared.nodes().length, 1);
  assert.equal(cleared.first, record.first);
  assert.throws(() => cleared.removeNode(cleared.first), /次の手が無い/);
  const [main1] = nodesAtPly(record, 1);
  assert.throws(() => cleared.removeNode(main1.id), /棋譜にそのノードが無い/);
  assert.throws(() => new Record().removeNode(main1.id), /棋譜にそのノードが無い/);
});

test("countSubtree は removeNode で消える手の数で、開始局面のノードは数えず、無いノードは undefined", () => {
  const record = importKIF(BRANCHED_KIF).record;
  const counts = record.nodes().map((node) => record.countSubtree(node.id));
  assert.deepEqual(counts, [10, 9, 7, 3, 2, 1, 2, 1, 1, 1, 1]);
  for (const node of record.nodes()) {
    assert.equal(record.countSubtree(node.id), record.nodes().length - record.removeNode(node.id).nodes().length);
  }
  const [main1] = nodesAtPly(record, 1);
  assert.equal(record.removeNode(record.first).countSubtree(record.first), 0);
  assert.equal(record.removeNode(record.first).countSubtree(main1.id), undefined);
});

test("branchesAt はノードと兄弟の行を返し、兄弟ごとに nodeDisplayText と nodeSfen を呼んだ結果と同じ", () => {
  const record = importKIF(BRANCHED_KIF).record;
  const [main3] = nodesAtPly(record, 3);
  assert.deepEqual(
    record.branchesAt(main3.id).map((row) => row.displayText),
    ["☗２二角成", "☗２六歩", "中断"],
  );
  const [main4] = nodesAtPly(record, 4);
  assert.deepEqual(
    record.branchesAt(main4.id).map((row) => row.displayText),
    ["☖同　銀"],
  );
  assert.deepEqual(rowsOf(record.branchesAt(record.first)), [
    { id: record.first, sfen: record.initialSfen.replace(/ \d+$/, " 1"), displayText: "開始局面" },
  ]);
  const viaLine = record.lineThrough(record.nodePath(main3.id))[3];
  assert.deepEqual(record.branchesAt(main3.id)[0], viaLine);
  for (const node of record.nodes()) {
    assert.deepEqual(rowsOf(record.branchesAt(node.id)), branchesByNode(record, node), `${node.ply} 手目`);
  }
  assert.equal(record.removeNode(main3.id).branchesAt(main3.id), undefined);
  assert.equal(new Record().branchesAt(main3.id), undefined);
});

const readers = { kif: importKIF, kifu: importKIF, ki2: importKI2, ki2u: importKI2, csa: importCSA };

test("題材の全部のノードで、branchesAt が兄弟ごとに nodeDisplayText と nodeSfen を呼んだ結果と同じ", (t) => {
  let subjects = 0;
  let nodes = 0;
  for (const { input } of subjectExpectations()) {
    const extension = input.slice(input.lastIndexOf(".") + 1);
    const text = subjectText(input);
    const record = extension in readers ? readers[extension](text).record : importJKFString(text);
    subjects += 1;
    for (const node of record.nodes()) {
      nodes += 1;
      assert.deepEqual(rowsOf(record.branchesAt(node.id)), branchesByNode(record, node), `${input} の ${node.ply} 手目`);
    }
  }
  t.diagnostic(`題材 ${subjects} 本、ノード ${nodes} 個`);
  // 題材の読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
  assert.ok(subjects >= 51, String(subjects));
});

test("カーソルは動かす関数で書き換わり、clone した別のカーソルは変わらない", () => {
  let record = new Record();
  const cursor = new RecordCursor(record);
  record = record.append(cursor, pawn76).append(cursor, pawn34);
  const kept = cursor.clone();
  assert.equal(cursor.goto(record, 0), true);
  assert.equal(cursor.current, record.first);
  assert.equal(kept.current, record.node(record.node(record.first).next).next);
  assert.equal(cursor.goForward(record), true);
  assert.equal(cursor.length(record), 2);
  assert.equal(cursor.moves(record).length, 3);
  assert.equal(cursor.movesBefore(record).length, 2);
});

test("足せない手は例外で返り、版もカーソルも変えず、同じインスタンスで次の呼び出しが通る", () => {
  const record = new Record();
  const cursor = new RecordCursor(record);
  const before = snapshot(record);
  assert.throws(() => record.append(cursor, pawn34), Error);
  assert.equal(cursor.current, record.first);
  assert.equal(snapshot(record), before);
  assert.equal(record.append(cursor, pawn76).nodes().length, 2);
});

test("壊れた入力は例外で返り、同じインスタンスで次の呼び出しが通る", () => {
  const record = new Record();
  assert.throws(() => new Record("壊れた SFEN"), Error);
  assert.throws(() => record.node("壊れた NodeId"), Error);
  // 書き出す文字列と別の書き方で同じノードを引けると、`===` で比べた結果と食い違う。
  assert.throws(() => record.node("+0.+0"), Error);
  assert.throws(() => record.node("00.00"), Error);
  assert.throws(() => record.node(42), Error);
  assert.throws(() => record.setComment("1.999999", "無いノード"), Error);
  assert.throws(() => record.append(new RecordCursor(record), { from: "盤の外" }), Error);
  assert.throws(() => record.setMetadata({ standard: [["知らないキー", ""]], custom: [] }), Error);
  assert.throws(() => record.setCustomData(record.first, () => 1), Error);
  assert.throws(() => record.setCustomData(record.first, 1n), Error);
  assert.equal(record.appendAfter(record.first, pawn84), undefined);
  assert.equal(record.append(new RecordCursor(record), pawn76).nodes().length, 2);
});

test("別の版のノードを渡すと、無いノードとして扱う", () => {
  const base = new Record();
  const one = base.appendAfter(base.first, pawn76);
  const other = new Record();
  assert.equal(other.node(one.node), undefined);
  assert.throws(() => other.setComment(one.node, "x"), Error);
  const cursor = new RecordCursor(other);
  assert.equal(cursor.gotoNode(other, one.node), false);
});

test("利用者のデータは JSON で表せる値だけを受け、黙って別の値に変えない", () => {
  const record = new Record();
  const cyclic = {};
  cyclic.self = cyclic;
  for (const value of [new Date(0), new Map([["a", 1]]), NaN, Infinity, [undefined], { a: undefined }, Symbol("s"), cyclic]) {
    assert.throws(() => record.setCustomData(record.first, value), Error, String(value));
  }
  const plain = Object.assign(Object.create(null), { list: [1, "a", true, null, { nested: 2 }] });
  assert.deepEqual(record.setCustomData(record.first, plain).node(record.first).customData, {
    list: [1, "a", true, null, { nested: 2 }],
  });
  // null は値として持ち、undefined は消す。
  assert.equal(record.setCustomData(record.first, null).node(record.first).customData, null);
  const cleared = record.setCustomData(record.first, { a: 1 }).setCustomData(record.first, undefined);
  assert.equal("customData" in cleared.node(cleared.first), false);
});

test("渡したオブジェクトが読む途中で投げても例外で返り、カーソルもインスタンスも使える（要件 17）", () => {
  const record = new Record();
  const cursor = new RecordCursor(record);
  const throwing = {
    ...pawn76,
    get to() {
      throw new Error("getter が投げた");
    },
  };
  assert.throws(() => record.append(cursor, throwing), /getter が投げた/);
  // getPrototypeOf の罠の中で自分を取り消す Proxy は、次の Array.isArray で投げる。
  const selfRevoking = Proxy.revocable(
    { ...pawn76 },
    {
      getPrototypeOf(target) {
        selfRevoking.revoke();
        return Reflect.getPrototypeOf(target);
      },
    },
  );
  assert.throws(() => record.append(cursor, selfRevoking.proxy), Error);
  // 例外の後も同じカーソルが使える。
  assert.equal(cursor.current, record.first);
  const appended = record.append(cursor, pawn76);
  assert.equal(cursor.goBack(appended), true);

  const { proxy, revoke } = Proxy.revocable({}, {});
  revoke();
  const throwingData = {
    get score() {
      throw new Error("データの getter が投げた");
    },
  };
  // WASM のスタックが戻らないと、千回ほどでインスタンスが止まる。
  for (let round = 0; round < 3000; round += 1) {
    assert.throws(() => record.append(cursor, pawn76, proxy), Error);
    assert.throws(() => record.setCustomData(record.first, throwingData), /データの getter が投げた/);
    assert.throws(() => record.setMetadata(proxy), Error);
  }
  assert.equal(record.append(cursor, pawn76).nodes().length, 2);
});

test("写せない値は、理由ごとに決まった文言の例外になる", () => {
  const record = new Record();
  const dataError = (data) => {
    try {
      record.setCustomData(record.first, data);
    } catch (error) {
      return error.message;
    }
    assert.fail("写せてしまった");
  };
  const nested = (depth) => {
    let value = { x: 1 };
    for (let index = 0; index < depth; index += 1) value = { v: value };
    return value;
  };
  const unreadable = "利用者のデータが JSON で表せる値でない: ";
  assert.equal(dataError(nested(128)), `${unreadable}入れ子が 128 段より深い（循環しているかもしれない）`);
  assert.equal(dataError({ a: Number.NaN }), `${unreadable}有限でない数 NaN`);
  // 数は Rust の書き方で書く。
  assert.equal(dataError({ a: -Infinity }), `${unreadable}有限でない数 -inf`);
  assert.equal(dataError({ a: Symbol("s") }), `${unreadable}JSON に無い種類の値 symbol`);
  assert.equal(dataError({ a: new Date(0) }), `${unreadable}素のオブジェクトでない値（Date・Map・クラスのインスタンスなど）`);
  assert.equal(dataError([undefined]), `${unreadable}undefined`);
  assert.equal(
    dataError({
      get a() {
        throw new Error("getter が投げた");
      },
    }),
    `${unreadable}読む途中で例外が投げられた: getter が投げた`,
  );
  assert.equal(
    dataError({
      get a() {
        throw "文字列";
      },
    }),
    `${unreadable}読む途中で例外が投げられた: 文字列`,
  );
  const longArray = (length) => new Proxy([], { get: (target, key) => (key === "length" ? length : Reflect.get(target, key)) });
  const HIRATE = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
  assert.throws(() => formatPV(HIRATE, longArray(1e21)), {
    message: "渡した値を読めない: 配列の長さ 1000000000000000000000 が 16777216 を超える",
  });
  assert.throws(() => formatPV(HIRATE, longArray(Number.NaN)), { message: "渡した値を読めない: 配列の長さ NaN が 16777216 を超える" });
});

test("手やオプションの読まない欄の関数は飛ばし、受け継いだ欄は読まない", () => {
  const record = new Record();
  const cursor = new RecordCursor(record);
  assert.equal(record.append(cursor, { ...pawn76, log: () => {}, big: 1n }, { log: () => {} }).nodes().length, 2);
  const illegal = { ...pawn76, from: { file: 5, rank: 5 } };
  assert.throws(() => record.append(new RecordCursor(record), illegal, Object.create({ ignoreValidation: true })), Error);
});

test("見出しは、同じキーを初めの位置に後の値でまとめ、空の値のキーを消す", () => {
  const record = new Record().setMetadata({
    standard: [
      ["title", "a"],
      ["blackName", ""],
      ["whiteName", "後手"],
      ["title", "b"],
    ],
    custom: [
      ["k", "1"],
      ["k", "2"],
      ["空", ""],
    ],
  });
  assert.deepEqual(record.metadata, {
    standard: [
      ["title", "b"],
      ["whiteName", "後手"],
    ],
    custom: [["k", "2"]],
  });
});

test("goto は数を手数に読む（負なら開始局面、NaN なら動かない、小数は切り上げた手数）", () => {
  let record = new Record();
  const cursor = new RecordCursor(record);
  for (const move of [pawn76, pawn34, pawn26]) record = record.append(cursor, move);
  const ply = () => record.node(cursor.current).ply;
  assert.equal(cursor.goto(record, -1), false);
  assert.equal(ply(), 0);
  assert.equal(cursor.goto(record, NaN), false);
  assert.equal(ply(), 0);
  assert.equal(cursor.goto(record, 1.5), false);
  assert.equal(ply(), 2);
  assert.equal(cursor.goto(record, 0.5), false);
  assert.equal(ply(), 1);
  assert.equal(cursor.goto(record, 3), true);
  assert.equal(cursor.goto(record, 1.5), false);
  assert.equal(ply(), 2);
  assert.equal(cursor.goto(record, 3), true);
  // 今の手数への goto は、動かずに着く。
  assert.equal(cursor.goto(record, 3), true);
  assert.equal(cursor.switchBranchByIndex(record, -1), false);
  assert.equal(cursor.switchBranchByIndex(record, 0), true);
});

