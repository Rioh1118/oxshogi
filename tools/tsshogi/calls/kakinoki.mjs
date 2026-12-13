import { RecordMetadataKey, kakinokiToMetadataKey, metadataKeyToKakinoki } from "tsshogi";
import { fn } from "./encode.mjs";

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

export default {
  kakinokiToMetadataKey: fn(names, kakinokiToMetadataKey),
  metadataKeyToKakinoki: fn(Object.values(RecordMetadataKey), metadataKeyToKakinoki),
};
