import * as tsshogi from "tsshogi";
import { fn } from "./encode.mjs";

export default Object.fromEntries(
  [
    "InvalidPieceNameError",
    "InvalidTurnError",
    "InvalidMoveError",
    "InvalidMoveNumberError",
    "InvalidDestinationError",
    "PieceNotExistsError",
    "InvalidLineError",
    "InvalidHandicapError",
    "InvalidBoardError",
    "InvalidHandPieceError",
    "InvalidUSIError",
  ].map((name) => [`${name}.constructor`, fn(["", "7g7f", "先手"], (data) => new tsshogi[name](data))]),
);
