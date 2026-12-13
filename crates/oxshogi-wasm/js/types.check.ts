// 書き出した `.d.ts` の型で、関数の引数と戻り値に型が付くことを tsc に見させる。走らせない。
import { detectRecordFormat, initSync, type RecordFormatType } from "../pkg/oxshogi_wasm.js";

declare const bytes: ArrayBuffer;
initSync({ module: bytes });
const format: RecordFormatType = detectRecordFormat("position startpos");
// @ts-expect-error 名前に無い値は RecordFormatType にならない
const unknown: RecordFormatType = "TXT";
export { format, unknown };
