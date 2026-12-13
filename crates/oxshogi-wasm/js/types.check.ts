// 書き出した `.d.ts` の型で、関数の引数と戻り値に型が付くことを tsc に見させる。走らせない。
import {
  detectRecordFormat,
  initSync,
  Record,
  RecordCursor,
  type Move,
  type NodeId,
  type NodeView,
  type RecordFormatType,
  type RecordMetadata,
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
  capturedPieceType: undefined,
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
export { format, unknown, wrong, next, node, metadata, moved, badMove };
