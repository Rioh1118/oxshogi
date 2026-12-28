//! 将棋の棋譜とルールを扱うライブラリ。
//!
//! 文字列かバイト列を受け取り、ファイル、ネットワーク、プロセスは使わない。公開する項目は、全部 crate のルートにある。
//!
//! # 棋譜を読む
//!
//! 形式が分からない場合は、バイト列なら [`import_record_bytes`]、文字列なら [`import_record`] を使う。
//! 形式が分かっている場合は、[`import_kif`]、[`import_ki2`]、[`import_csa`]、[`import_jkf_string`]、
//! [`import_usi`]、[`import_usen`] を使う。読み飛ばした行は、[`ImportedRecord::skipped_lines`] に入る（JKF にはない）。
//!
//! 判定だけをする場合は、[`detect_record_format`]、[`decode_record_bytes`]、[`detect_declared_encoding`] を使う。
//!
//! # 棋譜を書く
//!
//! [`export_kif`]、[`export_ki2`]、[`export_csa`]、[`export_jkf_string`]、[`export_bod`] を使う。
//! Shift_JIS などのバイト列にするには、[`encode_record_text`] を使う。
//!
//! # 棋譜と局面を扱う
//!
//! [`Record`] は、分岐のある指し手の木を持つ。[`Record::iter`] で全部の手をたどり、[`Node::position`] で局面を得る。
//! 位置は [`NodePath`] で表し、[`Record::find_node`] と [`Record::position_at`] に渡す。
//! 今の手を動かしながら使う場合は、[`RecordCursor`] を使う。
//!
//! [`Position`] は、合法手、王手、詰み、持将棋を判定し、SFEN を読み書きする。
//! 指し手の表記は [`format_move`] で作る。
//!
//! # 評価値と読み筋を扱う
//!
//! 手のコメントに書かれた評価値と読み筋を読み書きする。
//!
//! | 形式 | 読む | 書く |
//! | --- | --- | --- |
//! | CSA V3.0 | [`parse_csa_evaluation`]、[`parse_csa_pv`] | [`format_csa_evaluation`] |
//! | ShogiHome | [`parse_shogi_home_evaluations`] | [`format_shogi_home_evaluation`] |
//! | ShogiGUI | [`parse_shogi_gui_evaluations`] | [`format_shogi_gui_evaluation`] |
//!
//! コードの例は、リポジトリの `crates/oxshogi/examples/` にある。

#![warn(missing_docs)]
// 他人が書いたファイルを読むため、入力によって panic するとアプリ全体が落ちる。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// panic する外部のメソッドと、ファイル、ネットワーク、プロセスを使う関数を `clippy.toml` で禁止する（要件 19）。
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// テストは `data/` の棋譜を読む。
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

mod board;
mod color;
mod csa;
mod detect;
mod direction;
mod errors;
mod hand;
mod helpers;
mod jkf;
mod kakinoki;
mod moves;
mod piece;
mod position;
mod record;
mod square;
mod text;

pub use board::{Board, PowerDetectionOption};
pub use color::Color;
pub use csa::{
    export_csa, format_csa_evaluation, format_csa_move, import_csa, parse_csa_evaluation,
    parse_csa_pv, CsaEvaluation, CsaExportOptions, CsaV3Encoding, CsaV3Options, InvalidCsaError,
    InvalidCsaMoveError, InvalidCsaReason,
};
pub use detect::{
    decode_record_bytes, detect_declared_encoding, detect_record_format, encode_record_text,
    import_record, import_record_bytes, DecodedText, DetectedRecord, InvalidCharacterError,
    InvalidRecordBytesError, InvalidRecordError, RecordFormatType, TextEncoding,
    UnencodableCharacter,
};
pub use direction::Direction;
pub use errors::{
    InvalidBoardError, InvalidDestinationError, InvalidHandPieceError, InvalidLineError,
    InvalidMoveError, InvalidMoveNumberError, InvalidPieceNameError, InvalidSfenError,
    InvalidTurnError, InvalidUsiError, PieceNotExistsError, SkippedLine,
};
pub use hand::Hand;
pub use helpers::ReturnCode;
pub use jkf::{
    export_jkf, export_jkf_string, import_jkf, import_jkf_string, jkf_preset_to_sfen,
    InvalidJkfError, Jkf, JkfBoard, JkfColor, JkfConsumption, JkfFork, JkfForks, JkfHand, JkfHands,
    JkfHeader, JkfInitial, JkfInitialData, JkfKind, JkfMove, JkfMoveWithForksAndInfo,
    JkfPlaceFormat, JkfSpecial, JkfSquare, JkfTime,
};
pub use kakinoki::{
    export_bod, export_ki2, export_kif, format_kif_move, format_shogi_gui_evaluation,
    format_shogi_home_evaluation, import_ki2, import_kif, kakinoki_to_metadata_key,
    metadata_key_to_kakinoki, parse_shogi_gui_evaluations, parse_shogi_home_evaluations,
    FormatKifMoveOptions, InvalidKakinokiError, InvalidKakinokiReason, Ki2ExportOptions,
    KifExportOptions, ShogiGuiEvaluation, ShogiHomeEvaluation, ShogiHomeEvaluationOrigin,
};
pub use moves::{
    parse_usi_move, AnySpecialMove, Move, MoveFrom, MoveOrSpecialMove, PredefinedSpecialMove,
    SpecialMove, SpecialMoveType,
};
pub use piece::{Piece, PieceType, HAND_PIECE_TYPES};
pub use position::{
    count_jishogi_declaration_point, count_jishogi_point, count_not_existing_pieces,
    initial_position_type_to_sfen, judge_jishogi_declaration, try_square, DoMoveOption, EditFrom,
    EditMove, EditTo, InitialPositionSfen, InitialPositionType, JishogiDeclarationResult,
    JishogiDeclarationRule, PieceCounts, Position, PositionChange, RuleViolation,
};
pub use record::{
    black_player_name, black_player_name_prefer_short, import_usen, import_usi,
    next_color_from_usi, white_player_name, white_player_name_prefer_short, BranchSelection,
    Branches, ElapsedTotals, GameOutcome, GameRules, ImportedRecord, InvalidNodePathError,
    InvalidUsenError, InvalidUsiRecordError, Line, LineRow, MergeCounts, Node, NodeId, NodeMut,
    NodePath, NodePathNotFound, NodePathNotFoundKind, Record, RecordCursor, RecordEditError,
    RecordIter, RecordMergeError, RecordMetadata, RecordMetadataKey, UsiFormatOptions,
};
pub use square::Square;
pub use text::{
    format_move, format_pv, format_special_move, parse_moves, parse_pv, parse_usi_pv,
    piece_type_to_string_for_board, FormatMoveOptions,
};

/// この crate のテストと fuzz だけが使う。予告なく変わる。
#[doc(hidden)]
pub mod __private {
    pub use crate::color::{color_to_sfen, is_valid_sfen_color, parse_sfen_color, reverse_color};
    pub use crate::csa::{csa_special_move_name, parse_csa_move, special_move_by_name};
    pub use crate::direction::{
        direction_to_h_direction, direction_to_v_direction, movable_directions, resolve_move_type,
        reverse_direction, vector_to_direction_and_distance, DirectionToDeltaMap, HDirection,
        MoveType, VDirection, DIRECTIONS, DIRECTION_TO_DELTA_MAP,
    };
    pub use crate::helpers::time::{
        milliseconds_to_hhmmss, milliseconds_to_mss, seconds_to_hhmmss, seconds_to_mss,
    };
    pub use crate::kakinoki::KakinokiFormatType;
    pub use crate::moves::{any_special_move, special_move};
    pub use crate::piece::{
        is_promotable, piece_type_to_sfen, promoted_piece_type, unpromoted_piece_type, PIECE_TYPES,
    };
    pub use crate::position::{count_existing_pieces, is_promotable_rank};
    pub use crate::text::{
        direction_modifier, file_to_multi_byte_char, number_to_kanji,
        piece_type_to_string_for_move, rank_to_kanji, string_to_number, string_to_piece_type,
    };
}
