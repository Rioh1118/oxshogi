use crate::codec::{
    board_json, color_arg, color_json, do_move_option_arg, hand_json, int_arg, move_arg,
    move_from_arg, move_json, piece_arg, piece_counts_json, position_arg, position_json, returns,
    returns_nothing, square_arg, squares_json, str_arg, value_of, with_after,
    INITIAL_POSITION_SFENS, INITIAL_POSITION_TYPE_NAMES,
};
use oxshogi::__private::{count_existing_pieces, is_promotable_rank};
use oxshogi::{
    count_jishogi_declaration_point, count_jishogi_point, count_not_existing_pieces,
    initial_position_type_to_sfen, judge_jishogi_declaration, EditFrom, EditMove, EditTo,
    JishogiDeclarationResult, JishogiDeclarationRule, Position, PositionChange,
};
use serde_json::{json, Map, Value};

const JISHOGI_DECLARATION_RULE_NAMES: [(JishogiDeclarationRule, &str); 2] = [
    (JishogiDeclarationRule::General24, "general24"),
    (JishogiDeclarationRule::General27, "general27"),
];

fn jishogi_declaration_result_json(result: JishogiDeclarationResult) -> Value {
    json!(match result {
        JishogiDeclarationResult::Win => "win",
        JishogiDeclarationResult::Lose => "lose",
        JishogiDeclarationResult::Draw => "draw",
    })
}

/// 盤上の駒は `[筋, 段]`、持ち駒は `[手番, 種類]` で表す。
fn edit_from_arg(json: &Value) -> EditFrom {
    if json[0].is_string() {
        EditFrom::Hand(piece_arg(json))
    } else {
        EditFrom::Square(square_arg(json))
    }
}

/// マス目は `[筋, 段]`、持ち駒は手番の文字列で表す。
fn edit_to_arg(json: &Value) -> EditTo {
    if json.is_string() {
        EditTo::Hand(color_arg(json))
    } else {
        EditTo::Square(square_arg(json))
    }
}

fn position_change_arg(json: &Value) -> PositionChange {
    PositionChange {
        edit_move: json.get("move").map(|edit_move| EditMove {
            from: edit_from_arg(&edit_move["from"]),
            to: edit_to_arg(&edit_move["to"]),
        }),
        rotate: json.get("rotate").map(square_arg),
    }
}

pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let position = || position_arg(this);
    let outcome = match call {
        "InitialPositionSFEN" => returns(
            INITIAL_POSITION_SFENS
                .iter()
                .map(|&(key, sfen)| (key.to_owned(), json!(sfen)))
                .collect::<Map<_, _>>()
                .into(),
        ),
        "initialPositionTypeToSFEN" => returns(json!(initial_position_type_to_sfen(value_of(
            &INITIAL_POSITION_TYPE_NAMES,
            arg(0)
        )))),
        "isPromotableRank" => returns(json!(is_promotable_rank(
            color_arg(arg(0)),
            int_arg(arg(1))
        ))),
        "Position.constructor" => returns(position_json(&Position::new())),
        "Position.board" => returns(board_json(position().board())),
        "Position.color" => returns(color_json(position().color())),
        "Position.blackHand" => returns(hand_json(position().black_hand())),
        "Position.whiteHand" => returns(hand_json(position().white_hand())),
        "Position.hand" => returns(hand_json(position().hand(color_arg(arg(0))))),
        "Position.checked" => returns(json!(position().is_checked())),
        "Position.createMove" => returns(
            position()
                .create_move(move_from_arg(arg(0)), square_arg(arg(1)))
                .map_or(Value::Null, move_json),
        ),
        "Position.createMoveByUSI" => returns(
            position()
                .create_move_by_usi(str_arg(arg(0)))
                .map_or(Value::Null, move_json),
        ),
        "Position.listAttackers" => {
            returns(squares_json(position().list_attackers(square_arg(arg(0)))))
        }
        "Position.listAttackersByPiece" => returns(squares_json(
            position().list_attackers_by_piece(square_arg(arg(0)), piece_arg(arg(1))),
        )),
        "Position.isPawnDropMate" => returns(json!(position().is_pawn_drop_mate(move_arg(arg(0))))),
        "Position.isValidMove" => returns(json!(position().is_valid_move(move_arg(arg(0))))),
        "Position.doMove" => {
            let mut changed = position();
            let done = changed.do_move(move_arg(arg(0)), do_move_option_arg(args.get(1)));
            with_after(returns(json!(done)), position_json(&changed))
        }
        "Position.undoMove" => {
            let mut changed = position();
            changed.undo_move(move_arg(arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "Position.reset" => {
            let mut changed = position();
            changed.reset(value_of(&INITIAL_POSITION_TYPE_NAMES, arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "Position.sfen" => returns(json!(position().sfen())),
        "Position.getSFEN" => returns(json!(position().sfen_with_next_ply(int_arg(arg(0))))),
        "Position.resetBySFEN" => {
            let mut changed = position();
            let reset = changed.reset_by_sfen(str_arg(arg(0)));
            with_after(returns(json!(reset)), position_json(&changed))
        }
        "static Position.isValidSFEN" => returns(json!(Position::is_valid_sfen(str_arg(arg(0))))),
        "static Position.newBySFEN" => returns(
            Position::from_sfen(str_arg(arg(0)))
                .map_or(Value::Null, |parsed| position_json(&parsed)),
        ),
        "Position.copyFrom" => {
            let mut changed = position();
            changed.clone_from(&position_arg(arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "Position.clone" => returns(position_json(&position().clone())),
        "countExistingPieces" => returns(piece_counts_json(count_existing_pieces(&position_arg(
            arg(0),
        )))),
        "countNotExistingPieces" => returns(piece_counts_json(count_not_existing_pieces(
            &position_arg(arg(0)),
        ))),
        "Position.isValidEditing" => returns(json!(
            position().is_valid_editing(edit_from_arg(arg(0)), edit_to_arg(arg(1)))
        )),
        "Position.edit" => {
            let mut changed = position();
            let edited = changed.edit(position_change_arg(arg(0)));
            with_after(returns(json!(edited)), position_json(&changed))
        }
        "Position.setColor" => {
            let mut changed = position();
            changed.set_color(color_arg(arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "countJishogiPoint" => returns(json!(count_jishogi_point(
            &position_arg(arg(0)),
            color_arg(arg(1))
        ))),
        "countJishogiDeclarationPoint" => returns(json!(count_jishogi_declaration_point(
            &position_arg(arg(0)),
            color_arg(arg(1))
        ))),
        "judgeJishogiDeclaration" => {
            returns(jishogi_declaration_result_json(judge_jishogi_declaration(
                value_of(&JISHOGI_DECLARATION_RULE_NAMES, arg(0)),
                &position_arg(arg(1)),
                color_arg(arg(2)),
            )))
        }
        _ => return None,
    };
    Some(outcome)
}
