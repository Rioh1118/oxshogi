// 生成した `.d.ts` の型を tsc で検査する。実行はしない。

import {
  detectRecordFormat,
  doMove,
  exportJKF,
  exportKIF,
  formatMove,
  importJKF,
  importKIF,
  importRecordBytes,
  importUSEN,
  initSync,
  judgeJishogiDeclaration,
  jkfPresetToSFEN,
  kakinokiToMetadataKey,
  pieceTypeToStringForBoard,
  positionFromSFEN,
  positionToSFEN,
  Record,
  RecordCursor,
  type GameOutcome,
  type JKF,
  type KIFExportOptions,
  type Move,
  type PositionView,
  type TextEncoding,
  type NodeId,
  type NodeView,
  type RecordFormatType,
  type RecordMetadata,
  type RecordMetadataKey,
} from "../pkg/oxshogi_wasm.js";

declare const bytes: ArrayBuffer;
initSync({ module: bytes });
const format: RecordFormatType = detectRecordFormat("position startpos");
// @ts-expect-error 一覧にない名前
const unknown: RecordFormatType = "TXT";
// @ts-expect-error 戻り値の型が `any` でないこと
const wrong: "TXT" = detectRecordFormat("");

const pawn: Move = {
  from: { file: 7, rank: 7 },
  to: { file: 7, rank: 6 },
  promote: false,
  color: "black",
  pieceType: "pawn",
  capturedPieceType: null,
};
const record: Record = new Record();
const cursor: RecordCursor = new RecordCursor(record);
const next: Record = record.append(cursor, pawn, { ignoreValidation: true });
const id: NodeId = cursor.current;
const node: NodeView | undefined = next.node(id);
const metadata: RecordMetadata = next.metadata;
const moved: boolean = cursor.goBack(next);
// @ts-expect-error 手番は "black" か "white"
const badMove: Move = { ...pawn, color: "sente" };
// @ts-expect-error 引数はノードの識別子ではなくカーソル
record.removeCurrentMove(id);

const imported = importKIF("手合割：平手\n");
const opened: Record = imported.record;
const encoding: TextEncoding | undefined = importRecordBytes(new Uint8Array()).encoding;
const usen: [string, number] | undefined = importUSEN("~0.7g7f.", 0, 1).cursor.usen(opened);
const jkf: JKF = exportJKF(opened);
const reopened: Record = importJKF(jkf);
const options: KIFExportOptions = { returnCode: "\r\n" };
const kif: string = exportKIF(opened, options);
// @ts-expect-error 改行は "\n" か "\r\n"
exportKIF(opened, { returnCode: "\t" });
const view: PositionView | undefined = positionFromSFEN(opened.initialSfen);
const back: string | undefined = view && positionToSFEN(view);
// @ts-expect-error マス目は駒か null
positionToSFEN({ color: "black", board: ["pawn"], blackHand: [], whiteHand: [] });
const preset: string | undefined = jkfPresetToSFEN("5_L");
const key: RecordMetadataKey | undefined = kakinokiToMetadataKey("先手");
const kanji: string = pieceTypeToStringForBoard("dragon");
const after: string | undefined = doMove(opened.initialSfen, pawn);
const text: string = formatMove(opened.initialSfen, pawn);
const outcome: GameOutcome | undefined = cursor.judgeGameOutcome({ maxMoves: 256 });
// @ts-expect-error 規則は名前で渡す
judgeJishogiDeclaration(0, opened.initialSfen, "black");
export {
  format,
  unknown,
  wrong,
  next,
  node,
  metadata,
  moved,
  badMove,
  reopened,
  encoding,
  usen,
  kif,
  view,
  back,
  preset,
  key,
  kanji,
  after,
  text,
  outcome,
};
