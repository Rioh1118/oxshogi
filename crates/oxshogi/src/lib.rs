//! # oxshogi
//!
//! 将棋の棋譜とルールを扱うライブラリ。文字列かバイト列を受けて読み書きし、ファイル・ネットワーク・プロセスに触らない。
//!
//! 公開の項目は、どれも crate のルートから引く（`oxshogi::Record` など）。用途ごとの入口は次のとおり。
//!
//! - 読む: 形式を判定して読むのは [`import_record_bytes`]（バイト列）と [`import_record`]（文字列）。形式が分かっていれば
//!   [`import_kif`]・[`import_ki2`]・[`import_csa`]・[`import_jkf_string`]・[`import_usi`]・[`import_usen`]。
//!   行で読む形式の読み手は、棋譜と読み飛ばした行を [`ImportedRecord`] で返す
//! - 書く: [`export_kif`]・[`export_ki2`]・[`export_csa`]・[`export_jkf_string`]・[`export_bod`]。
//!   文字列を Shift_JIS などのバイト列にするのは [`encode_record_text`]
//! - 手のコメントに書かれた評価値と読み筋: CSA V3.0 の `'**` の行は [`parse_csa_evaluation`] で読み、
//!   [`format_csa_evaluation`] で書く。読み筋を局面の上の指し手にするのは [`parse_csa_pv`]。ShogiHome の
//!   `#評価値=…` の行は [`parse_shogi_home_evaluations`] と [`format_shogi_home_evaluation`]、ShogiGUI の
//!   `*対局 … 評価値 …` の行は [`parse_shogi_gui_evaluations`] と [`format_shogi_gui_evaluation`]
//! - 文字コードと形式の判定: [`decode_record_bytes`]（バイト列を文字列に）、[`detect_declared_encoding`]（BOM などの名乗り）、
//!   [`detect_record_format`]（文字列の形式）
//! - 位置から局面を引く: 棋譜の木（[`Record`]）の中の位置は [`NodePath`]。[`Record::find_node`] でノードを、
//!   [`Record::position_at`] で局面を引く
//! - 棋譜の全局面を位置と一緒に辿る: [`Record::iter`] で全部のノードを辿り、[`Node::path`] で位置を、[`Node::position`] で
//!   局面を引く。今の手を動かしながら局面を持ち回すのは [`RecordCursor`]
//!
//! 局面（[`Position`]）は SFEN で読み書きし、合法手・王手・詰み・千日手・持将棋も扱う。指し手の表記は [`format_move`]。
//! 使い方の例は crate の `examples/` にある。

// 利用者は git のタグでこの crate を固定して使う。公開する項目がそのまま約束になる。
#![warn(missing_docs)]
// 利用者は Tauri のアプリで、panic はアプリを落とす。入力は他人が書いたファイルなので、
// 入力から届く経路に panic を置かない。
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
// 上の lint はこの crate の中しか見ない。他の crate の panic するメソッドと、ファイル・
// ネットワーク・プロセスへの入口は `clippy.toml` が並べる（要件 19）。
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
// テストは `data/` の棋譜をファイルから読む。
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

/// crate 自身のテストと fuzz のための入口。公開の API ではなく、版の約束に入らない。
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
