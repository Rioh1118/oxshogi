import { colorToSFEN, isValidSFENColor, parseSFENColor, reverseColor } from "tsshogi";
import { fn } from "./encode.mjs";
import { colors, colorStrings } from "./inputs.mjs";

export default {
  reverseColor: fn(colors, reverseColor),
  colorToSFEN: fn(colors, colorToSFEN),
  isValidSFENColor: fn(colorStrings, isValidSFENColor),
  parseSFENColor: fn(colorStrings, parseSFENColor),
};
