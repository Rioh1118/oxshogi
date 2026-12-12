import { RecordMetadataKey, kakinokiToMetadataKey, metadataKeyToKakinoki } from "tsshogi";
import { fn } from "./encode.mjs";

// 標準のキーの全部の語と、語でない文字列。`Object.prototype` の名前（`toString` など）は、tsshogi が関数を返し、
// Rust の型で表せないので並べない（tsshogi と違える所の一覧 #2 の候補）。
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

export default {
  kakinokiToMetadataKey: fn(names, kakinokiToMetadataKey),
};
