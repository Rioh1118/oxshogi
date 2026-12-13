// 入れたパッケージの型を、名前 `oxshogi` から tsc が引けることを見る（`exports` の `types`）。
import { importRecord, type DetectedRecord } from "oxshogi";

const detected: DetectedRecord = importRecord("");
// @ts-expect-error 引数は文字列だけ
importRecord(1);
export { detected };
