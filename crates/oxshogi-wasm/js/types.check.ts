// 書き出した `.d.ts` の型で、関数の引数と戻り値に型が付くことを tsc に見させる。走らせない。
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
// @ts-expect-error 名前に無い値は RecordFormatType にならない
const unknown: RecordFormatType = "TXT";
// @ts-expect-error 戻り値は RecordFormatType で、any に崩れていない
const wrong: "TXT" = detectRecordFormat("");

// 版とカーソル。編集の関数は新しい版（Record）を返す。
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
// @ts-expect-error 今の手を消す関数はカーソルを受ける
record.removeCurrentMove(id);

// 読み・書き・表示。局面は SFEN の文字列で渡し、変えた局面も SFEN で返る。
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
// positionFromSFEN の値を、そのまま positionToSFEN に渡せる。
const back: string | undefined = view && positionToSFEN(view);
// @ts-expect-error 盤の升は駒か null
positionToSFEN({ color: "black", board: ["pawn"], blackHand: [], whiteHand: [] });
const preset: string | undefined = jkfPresetToSFEN("5_L");
const key: RecordMetadataKey | undefined = kakinokiToMetadataKey("先手");
const kanji: string = pieceTypeToStringForBoard("dragon");
const after: string | undefined = doMove(opened.initialSfen, pawn);
const text: string = formatMove(opened.initialSfen, pawn);
const outcome: GameOutcome | undefined = cursor.judgeGameOutcome({ maxMoves: 256 });
// @ts-expect-error 入玉宣言の規則は名前で渡す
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
