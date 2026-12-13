import {
  InitialPositionSFEN,
  Position,
  RecordMetadataKey,
  Square,
  exportBOD,
  exportKI2,
  exportKIF,
  formatKIFMove,
  importKI2,
  importKIF,
  kakinokiToMetadataKey,
  metadataKeyToKakinoki,
} from "tsshogi";
import { entry, fn, nodesOf } from "./encode.mjs";
import { exportRecords } from "./export-records.mjs";
import { handmadeMoves, playsAfterMoves, sampleMoves } from "./inputs.mjs";
import { records } from "./record.mjs";
import { goldRecords, illegalMoveRecords, shapeKi2Inputs, shapeKifInputs, shapeRecords } from "./shapes.mjs";

// 標準のキーの全部の語と、語でない文字列。`Object.prototype` の名前（`toString` など）は、tsshogi が関数を返し、
// Rust の型で表せないので並べない（DIFF-003）。
const names = [
  ...Object.values(RecordMetadataKey).map(metadataKeyToKakinoki),
  "",
  "x",
  "手合割",
  "先手 ",
  " 先手",
  "先手：",
  "せんて",
  "Sente",
];

// KIF の指し手。題材の全部の指し手（直前の手と組）を、空白を足すかの両方で書く。ほかに、成った駒・成る手・打つ手の
// 字数の違い（空白を足す分かれ道）、駒落ちの初手、盤の外の升、成る打ち。
const handicapMoves = Object.values(InitialPositionSFEN)
  .map((sfen) => Position.newBySFEN(sfen))
  .flatMap((position) => position.listAttackers(new Square(5, 4)).map((from) => position.createMove(from, new Square(5, 4))))
  .filter((move) => move !== null);
const craftedMoves = [...sampleMoves, ...sampleMoves.map((move) => move.withPromote()), ...handicapMoves, ...handmadeMoves];
const kifMoves = [
  ...playsAfterMoves.flatMap(({ move, lastMove }) => [
    { move, options: { prev: lastMove } },
    { move, options: { prev: lastMove, padding: true } },
  ]),
  ...craftedMoves.flatMap((move) => [
    { move, options: undefined },
    { move, options: { prev: move, padding: true } },
    { move, options: { padding: false } },
    { move, options: { padding: true } },
  ]),
];

// KIF・KI2 の読み手。題材の棋譜（`data/tests/`）は棋譜の正解（`data/tsshogi/`）にあり、棋譜の差分テストが比べる。
// ここは、題材に無い形を作った入力で呼ぶ。読めなかったときはエラーの name・message・data を比べる。
//
// 次の入力は並べない。tsshogi と違う結果を返すと決め、件のテストが受け持つ。
// - tsshogi の知らない手合割5種（`三枚落ち` など）。Rust は spec の配置で読む（DIFF-012）
// - `toString` などの `Object.prototype` の名前の見出しのキーと終局の語（DIFF-019）
const kifHeading = "手数----指手---------消費時間--";
const lines = (...rows) => rows.join("\n");

export const kifInputs = [
  "",
  "\n\n",
  lines("先手：A", "後手：B", kifHeading),
  // 指し手と消費時間。時間の書き方の揺れ（空白、時の欄、合計の無い時間、分の大きな値、括弧の閉じない時間）。
  lines(
    kifHeading,
    "   1 ７六歩(77)   ( 0:01/00:00:01)",
    "   2 ３四歩(33)   (1:02/00:01:03)",
    "   3 ２二角成(88) ( 12:34/)",
    "   4 同　銀(31)   (  0:05/00:12:44) +",
    "   5 ４五角打     (100:00/01:52:44)",
    "   6 ４四歩(43)   (0:7/0:0:0) ( 0:09/00:00:00)",
    "   7 ７八金(69)   ( 0:01/00:00:01",
    "   8 ５二玉(51)   x( 0:03/00:00:03)y",
    "   9 中断         ( 0:02/00:00:02)",
  ),
  // 成・不成・打・異体の駒の名前・`同` の後の空白・手番の記号。
  lines(
    "   1 ７六歩(77)",
    "   2 ３四歩(33)",
    "   3 ２二角不成(88)",
    "   4 ２二角成(88)",
    "   5 同銀(31)",
    "   6 ▲８八馬打",
    "   7 △同　　　飛(82)",
    "   8 ５五全打",
    "   9 ５八玉(59)",
    "  10 ５二王(51)",
    "  11 ２八竜(28)",
    "  12 ２八龍(28)",
  ),
  // 特殊な指し手の全部の語と、知らない名前。
  ...["中断", "投了", "持将棋", "千日手", "詰み", "詰", "不詰", "切れ負け", "反則勝ち", "反則負け", "入玉勝ち", "不戦勝", "不戦敗", "封じ手", "トライ", "ＸＹＺ"].map(
    (word) => lines("   1 ７六歩(77)", `   2 ${word}`),
  ),
  // 相手の駒を動かす手を戻してから分岐する。tsshogi は戻すとき、手番の側の色で駒を置き直す。
  "   1 ７六歩(77)\n   2 ３四歩(33)\n   3 ５二金(41)\n   4 ６八銀(79)\n変化：3手\n   3 ２六歩(27)\n   4 ４二金(41)\n   5 ４八銀(39)\n",
  "   1 ２二角成(88)\n   2 ２八飛(82)\n変化：1手\n   1 ７六歩(77)\n   2 ８四飛(88)\n   3 ２二角(88)\n",
  "   1 ５九玉(51)\n変化：1手\n   1 ５八玉(59)\n   2 ５二玉(51)\n   3 ５一玉(52)\n",
  // 名前だけの特殊な指し手の後ろの手は、その分岐になる。後ろに続く手も、選んだ分岐を辿る。
  lines("   1 ７六歩(77)", "   2 封じ手", "*封じ手のコメント", "   3 ３四歩(33)", "   4 ２六歩(27)", "   5 投了"),
  // 分岐。手数を飛ばす・戻る手、`変化：` の行、同じ手の分岐、分岐の中の分岐。
  lines(
    kifHeading,
    "   1 ７六歩(77)",
    "   2 ３四歩(33)",
    "   3 ２六歩(27)",
    "   4 投了",
    "",
    "変化：2手",
    "   2 ８四歩(83)",
    "   3 ６八銀(79)",
    "",
    "変化：3手",
    "   3 ２六歩(27)",
    "   4 ８五歩(84)",
    "変化：1手",
    "   1 ２六歩(27)",
    "   2 ８四歩(83)",
    "   2 ３四歩(33)",
    "  10 ７六歩(77)",
  ),
  lines("   1 ７六歩(77)", "   5 ３四歩(33)", "   3 ２六歩(27)"),
  // 手数を戻ってから先へ進む手は、最後に足したか選んだ分岐を辿る（最初の分岐ではない）。
  lines("   1 ７六歩(77)", "   2 ３四歩(33)", "   3 ２六歩(27)", "   2 ８四歩(83)", "   1 ７六歩(77)", "   3 ６八銀(79)"),
  // 今の手より前の手数の特殊な指し手は、その手数の分岐になる。
  lines("   1 ７六歩(77)", "   2 ３四歩(33)", "   2 投了"),
  lines("   1 ７六歩(77)", "   2 ３四歩(33)", "   1 中断", "   2 ８四歩(83)"),
  // コメントとしおり。指し手の前、空のコメント、空白だけのコメント、続けて書いたしおり。
  lines(
    "*開始局面のコメント",
    "&開始局面のしおり",
    "*",
    "   1 ７六歩(77)",
    "*1手目のコメント",
    "*  ",
    "&しおり1",
    "&しおり2",
    "   2 投了",
    "*投了のコメント",
  ),
  // 見出し。標準のキー・知らないキー・半角のコロン・値のコロン・空の値・同じキー・指し手の後の見出し・
  // 空白で始まるキー・指し手の前の `変化：`・`#` の行。
  lines(
    "#KIF version=2.0 encoding=UTF-8",
    "開始日時：2024/01/02 10:00",
    "棋戦:半角のコロン",
    "表題：a：b",
    "備考：",
    "独自のキー：値",
    "先手：A",
    "先手：A2",
    " 先手：空白のある語",
    "キー 空白：値",
    "変化：3手",
    "   1 ７六歩(77)",
    "後手：B",
    "最大手数：256",
  ),
  // 読み飛ばす行。知らない行、空白だけの行、局面図の飾りの行、KIF の終局の句、改行の揺れ。
  lines(
    "知らない行",
    "   ",
    "\u3000",
    "手数＝0    まで",
    "  ９ ８ ７ ６ ５ ４ ３ ２ １",
    "+---------------------------+",
    kifHeading,
    "   1 ７六歩(77)",
    "途中の知らない行",
    "   2 ３四歩(33)",
    "まで2手で中断",
  ),
  "   1 ７六歩(77)\r\n   2 ３四歩(33)\r\r\n*コメント\r\n",
  // 最後の行の末尾の `\r` は、後ろに `\n` が無いので除かない。
  "   1 ７六歩(77)\r\n   2 投了\r",
  "先手：A\r\n*c\r",
  "先手：A\r\n後手：B\r\r",
  "   1 ７六歩(77)\r   2 ３四歩(33)\u2028   3 ２六歩(27)\n",
  // 手合割。tsshogi の知っている全部・その他・知らない名前・前後の空白。
  ...["平手", "香落ち", "右香落ち", "角落ち", "飛車落ち", "飛香落ち", "二枚落ち", "四枚落ち", "六枚落ち", "八枚落ち", "十枚落ち", "その他", "詰将棋", " 二枚落ち\u3000", "ニ枚落ち"].map(
    (name) => lines(`手合割：${name}`, "   1 ５二玉(51)"),
  ),
  "手合割:香落ち\n   1 投了",
  // 局面図（BOD）。上手・下手、駒の無い升、持ち駒の書き方（数、空白の無い並び、なし、玉と成った駒）。
  lines(
    "手合割：平手",
    "上手の持駒：飛二　角",
    "  ９ ８ ７ ６ ５ ４ ３ ２ １",
    "+---------------------------+",
    "| ・ ・ ・ ・v玉 ・ ・ ・ ・|一",
    "| ・ ・ ・ ・ ・ ・ ・ ・ ・|二",
    "| ・ ・ ・ ・ 金 ・ ・ ・ ・|三",
    "| ・ ・ ・ ・ ・ ・ ・ ・ ・|四",
    "| ・ ・ ・ ・ ・ ・ ・ ・ ・|五",
    "| ・ ・ ・ ・ ・ ・ ・ ・ ・|六",
    "| ・ ・ ・ ・ ・ ・ ・ ・ ・|七",
    "| ・ ・ ・ ・ ・ ・ ・ ・ ・|八",
    "| ・ ・ ・ ・ 玉 ・ ・ ・ ・|九",
    "+---------------------------+",
    "下手の持駒：金四　銀十八 歩なし",
    "下手番",
    "手数----指手---------消費時間--",
    "   1 ５二金打",
    "   2 同　玉(51)",
  ),
  lines("後手の持駒：飛角金銀二", "先手の持駒：なし", "後手番", "   1 ５二金打"),
  lines("先手の持駒：玉　と二　杏", "   1 投了"),
  lines("|v香v桂v銀v金v玉v金v銀v桂v香|一", "| ・v飛 ・ ・ ・ ・ ・v角 ・|十", "   1 ５八玉(59)"),
  lines("先手の持駒：", "後手の持駒：\u3000", "上手番", "下手番"),
  // 詰将棋。手合割の行が無く、盤と持ち駒だけ。
  lines(
    "後手の持駒：飛二　角二　金四　銀四　桂四　香四　歩十八",
    "|v香 ・ ・ ・ ・ ・ ・ ・ ・|一",
    "| ・ ・ ・ ・ ・ ・ ・ ・v玉|二",
    "先手の持駒：金",
    "   1 １三金打",
    "   2 詰み",
  ),
  // 読めない入力。
  lines("| ・ ・ ・|一"),
  lines("| ・ ・ ・ ・ ・ ・ ・ ・ ・|〇"),
  lines("先手の持駒：桂２　X"),
  lines("後手の持駒：残り全部"),
  lines("   0 ７六歩(77)"),
  lines("   1 同　歩(77)"),
  lines("   1 ７六歩(76)"),
  lines("   1 ７六歩(77)", "手合割：平手"),
  lines("   1 ７六歩(77)", "|v香v桂v銀v金v玉v金v銀v桂v香|一"),
  lines("   1 ７六歩(77)", "先手番"),
  lines("   1 ７六歩(77)", "▲３四歩"),
  lines("   1 ７六歩(77)", "   2 "),
  lines("   1 \u3000７六歩(77)"),
  // 手数 0 の特殊な指し手と、行の途中の改行の字。
  lines("   1 ７六歩(77)", "   0 投了"),
  lines("   1 ７六歩(77)\u2028( 0:05/00:00:05)", "   2 投了\u2029( 0:06/00:00:11)"),
  lines("   1 ７六歩(77) x\u2028( 0:05/00:00:05)", "   2 投了 y\r( 0:06/00:00:11)", "   3 ２六歩(27)\u3000( 0:07/00:00:07)"),
];

export const ki2Inputs = [
  "",
  lines("先手：A", "後手：B", "▲７六歩    △３四歩    ▲２六歩", "△８四歩"),
  lines("☗７六歩☖３四歩", "▼２六歩", "▽８四歩"),
  // 相対表記・同・成・不成・打。
  lines(
    "▲７六歩    △３四歩    ▲２二角成  △同　銀    ▲８八銀    △３三角",
    "▲７七角    △同角成    ▲同桂      △４四角打  ▲６六角打  △同　角不成",
  ),
  // 終局の句の全部。
  ...[
    "まで2手で先手の勝ち",
    "まで2手で後手の勝ち",
    "まで2手で時間切れにより後手の勝ち",
    "まで2手で先手の反則勝ち",
    "まで2手で先手の反則負け",
    "まで2手で先手の入玉勝ち",
    "まで2手で千日手",
    "まで2手で持将棋",
    "まで2手で中断",
    "まで2手で詰み",
    "まで2手で詰",
    "まで2手で不詰",
    "まで2手で切れ負け",
    "まで2手で不戦勝",
    "まで2手で封じ手",
    "まで2手で知らない句",
    "まで、2手で中断",
    "まで2手",
    "まで",
    "まで手で投了",
    "まで　2 手 で 投 了",
  ].map((last) => lines("▲７六歩    △３四歩", last)),
  // 分岐。
  lines(
    "▲７六歩    △３四歩    ▲２六歩",
    "まで3手で中断",
    "",
    "変化：2手",
    "△８四歩    ▲６八銀",
    "",
    "変化：3手",
    "▲２六歩    △８五歩",
    "",
    "変化：1手",
    "▲２六歩",
    "*分岐のコメント",
    "&分岐のしおり",
  ),
  lines("変化：1手", "▲７六歩"),
  lines("▲７六歩", "変化：  2手"),
  // コメント・しおり・見出し・読み飛ばす行。
  lines("*開始局面のコメント", "&開始局面", "▲７六歩", "*1手目", "知らない行", "  ", "後手：B", "△３四歩"),
  // 手合割と局面図。
  lines("手合割：香落ち", "△３四歩    ▲７六歩"),
  lines("手合割：その他", "|v香 ・ ・ ・v玉 ・ ・ ・ ・|一", "後手番", "△５二玉"),
  // 読めない入力。
  lines("▲７六歩", "変化：0手", "▲２六歩"),
  lines("▲７六歩", "変化：3手", "▲２六歩"),
  lines("▲７六歩", "変化：x手"),
  lines("▲７六歩    △３四歩    ▲８八角"),
  lines("▲７六歩", "   2 ３四歩(33)"),
  lines("▲７六歩", "手合割：平手"),
  lines("▲同　歩"),
];

// 書き手。題材の棋譜、record.mjs の作った棋譜、shapes.mjs の行の形の棋譜と金の並びの全部を既定の書き方で、書き手のための作った棋譜（export-records.mjs）を
// 改行と先頭のコメントの指定の全部の組で書く。
const writtenRecords = [...exportRecords, ...records, ...shapeRecords, ...goldRecords];
const kifOptions = [{ returnCode: "\r\n" }, { comment: "1行目\n2行目" }, { comment: "" }, { returnCode: "\r\n", comment: "a" }];
const exportKIFCalls = [
  ...writtenRecords.map((record) => entry(undefined, [record], () => exportKIF(record))),
  ...exportRecords.flatMap((record) => kifOptions.map((options) => entry(undefined, [record, options], () => exportKIF(record, options)))),
];
const exportKI2Calls = [
  ...[...writtenRecords, ...illegalMoveRecords].map((record) => entry(undefined, [record], () => exportKI2(record))),
  ...exportRecords.map((record) => entry(undefined, [record, { returnCode: "\r\n" }], () => exportKI2(record, { returnCode: "\r\n" }))),
];

// 局面図。tsshogi は棋譜の今の局面を書くので、ノード（forEach の並びの添字）へ動いてから書き、分岐の選択を戻す。
// 書き手のための作った棋譜は全部のノードで、題材の棋譜は最初と2つ目と最後のノードで書く。
function bodAt(record, index, options) {
  const node = nodesOf(record)[index];
  return entry(undefined, [record, index, ...(options === undefined ? [] : [options])], () => {
    record.gotoNode(node);
    try {
      return exportBOD(record, options);
    } finally {
      record.resetAllBranchSelection();
      record.goto(0);
    }
  });
}
const exportBODCalls = [
  ...exportRecords.flatMap((record) => nodesOf(record).map((_, index) => bodAt(record, index))),
  ...records.flatMap((record) => {
    const last = nodesOf(record).length - 1;
    return [...new Set([0, Math.min(1, last), last])].map((index) => bodAt(record, index));
  }),
  ...exportRecords.slice(0, 3).map((record) => bodAt(record, 1, { returnCode: "\r\n" })),
];

export default {
  kakinokiToMetadataKey: fn(names, kakinokiToMetadataKey),
  metadataKeyToKakinoki: fn(Object.values(RecordMetadataKey), metadataKeyToKakinoki),
  formatKIFMove: kifMoves.map(({ move, options }) => entry(undefined, [move, options], () => formatKIFMove(move, options))),
  importKIF: fn([...kifInputs, ...shapeKifInputs], importKIF),
  importKI2: fn([...ki2Inputs, ...shapeKi2Inputs], importKI2),
  exportKIF: exportKIFCalls,
  exportKI2: exportKI2Calls,
  exportBOD: exportBODCalls,
};
