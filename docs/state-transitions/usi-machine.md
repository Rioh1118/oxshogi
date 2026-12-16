# 状態遷移表: エンジン1本との USI のやりとり

`oxshogi-usi` の `machine` モジュール（`UsiMachine`）が持つ、エンジンのプロセス1本とのやりとりの状態と判定。
状態機械は**プロセス・標準入出力・時計・非同期の実行環境を持たない**。持ち主（obs-shogi なら、プロセスを起こしてタスク1本で
回すアクター）が、受けた行と手順のリクエストを着いた順に渡し、出たこと（`Effect`）を出た順に行う。

この文書は、obs-shogi の `docs/state-transitions/engine.md` の節「1本のプロセスの USI の状態」（版 `62c800cd`）を写し、
この crate の名前に合わせたもの。obs-shogi は MIT ライセンスで、著作権は Rioh1118（`NOTICE.md`）。
写したときに落としたものは次の3つ。表のセルのうち Q0/L5、Q2c/L3、Q2c/L4、Q3/R1、Q5/R1 は、写した後に直した（`docs/decisions.md` の「エンジン1本との USI の手順を状態機械にすること」）。

- 「台本:」の欄。実プロセス（台本のエンジン）で同じ経路を踏むテストで、プロセスを起こす側の obs-shogi にある
- 対局の受入テスト（U0:T1 など）への参照。同じ理由で obs-shogi にある
- 節「アクターとハンドル」と「載せ替えの前に要るテスト」。プロセスを持つ側の話

**表の全セルは、列ごとに1本のテストが固定する**（各表の「テスト」の行。どれも `crates/oxshogi-usi/src/machine/tests.rs`）。
1本のテストが8つの行（Q0〜Q5）を全部作り、1つの入力を当てて、出たことと着いた状態を行ごとに突き合わせる。
加えて `crates/oxshogi-usi/src/machine/model.rs` が、この表から作った小さなモデルと状態機械を、入力の列で突き合わせる。そこでは、答えが出したチケットに1回だけ届くことと、閉じたら待っていた者が全部答えを受けたこと（不変条件4）も見る。

## 状態

| 記号 | 状態 | 判定（`machine.rs` の `State` と `Naming`） |
| ---- | ---- | ---- |
| **Q0** | 名前の問い合わせの前 | `Unready` で、名前の問い合わせが済んでいない（`Naming::Collecting`）。起こした直後はここ |
| **Q1** | 準備前 | `Unready` で、名前の問い合わせを終えている。`isready` を送ったか（準備のチケットがあるか）は問わない |
| **Q2** | 待機 | `Idle` |
| **Q2c** | 値の確認中 | `Checking`。Q1 か Q2 から入り、値の確認の `usiok` を待つ。答えが来たら元の Q1 か Q2 へ戻る |
| **Q3** | 探索中 | `Searching`（`ponder` が偽）。本番の探索1本が走っている（`bestmove` がまだ。詰み探索 `go mate` なら `checkmate` がまだ） |
| **Q3p** | 先読み中 | `Searching`（`ponder` が真）。`go ponder` の探索1本が走っている |
| **Q4** | 止め待ち | `Stopping`。探索へ `stop` を書いたが最後の行（`bestmove`、詰み探索なら `checkmate` も）がまだ。**待つ者が諦めても Q4 のまま**（時計は状態機械に入れない） |
| **Q5** | 閉じた | `Closed`。理由は `EngineEnd`（`Requested` / `Exited` / `Stalled`）。**吸収状態**で、`Requested` が他の理由より優先する |

**名前の問い合わせは準備と別に進む**（`Naming`）。名前を返さずに準備するエンジンも準備でき、探索できる。
そのエンジンは Q2〜Q4 でも「問い合わせの前」の印を持ち、名前を頼まれると、Q2 なら `usi` を書き、Q2c なら確認の `usiok` を待ち、
Q3・Q3p・Q4 なら断る（不変条件3）。`id` と `option` の行を集めるのは、問い合わせの前の間ずっと（どの行でも）。

## 入力

| 記号 | 入力 | 渡す関数 |
| ---- | ---- | ---- |
| **L1** | `id name` / `id author` | `on_line` |
| **L2** | `option` の行 | `on_line`（読めない `option` の行も、宣言の側で数える） |
| **L3** | `usiok` | `on_line` |
| **L4** | `readyok` | `on_line` |
| **L5** | `info`（`info string` を含む） | `on_line` |
| **L6** | `checkmate` | `on_line`（読めない `checkmate` の行も `MateAnswer::Unreadable` として受ける） |
| **L7** | `bestmove` | `on_line` |
| **L8** | 出力の終わり | `on_output_end`（標準出力の終わりか読み取りの失敗。判定は持ち主） |
| **L9** | 読めない行 | `on_line` |
| **W1** | 書き込みが詰まった | `on_write_stalled`（上限の時間は持ち主が持つ） |
| **R1** | 名前の問い合わせ | `identify` |
| **R2** | 準備（`setoption` を並べて `isready`） | `prepare` |
| **R3** | 値の確認（`setoption` と `usi`） | `check_value` |
| **R4** | 新しい対局（`usinewgame`） | `new_game` |
| **R5** | 探索（`position` と `go`） | `search` |
| **R6** | `ponderhit` | `ponderhit` |
| **R7** | 止める | `stop` |
| **R8** | 探索を止めずに捨てる | `drop_search` |
| **R9** | 終局（`gameover`） | `game_over` |
| **R10** | `quit` | `quit` |
| **R11** | kill | `kill` |

## 表: 受けた行と書き込み

`—` は「何もしない（行は捨てる）」。

|  | L1 id | L2 option | L3 usiok | L4 readyok | L5 info | L6 checkmate | L7 bestmove | L8 出力の終わり | L9 読めない行 | W1 詰まった |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Q0** | 名前と作者を集める | 宣言に溜める（上限 `MAX_OPTIONS` と `MAX_DECLARED_BYTES`。`declared.rs` の `declared_options_are_kept_only_while_open` ほか） | 名前があれば答えを覚えて答える → Q1。名前が無ければ断り（`NoIdName`）、Q0 のまま集め直す | 準備のチケットが無ければ —。あれば Q1 と同じ | 準備の待ちがあれば Q1 と同じ。無ければ — | — | — | → Q5（`Exited`）。問い合わせの待ちに「`usiok` の前に終わった」 | —（数えて間引いて記録するのは持ち主。時計が要る） | → Q5（`Stalled`） |
| **Q1** | — | —（宣言は閉じている） | — | 準備のチケットがあれば、全部に途中の `info string` を答え → Q2。無ければ — | `info string` を準備の待ちの文に足す（合計 `MAX_INFO_STRING_BYTES` まで。超えた文は捨て、答えの前に捨てた数を記録に残す。`info_strings_while_waiting_stop_at_the_limit`） | — | — | → Q5（`Exited`）。準備の待ちに「準備の前に終わった」 | Q0 と同じ | → Q5（`Stalled`） |
| **Q2** | — | — | — | — | — | — | 頼んでいない `bestmove`。捨てて記録する | → Q5（`Exited`） | Q0 と同じ | → Q5（`Stalled`） |
| **Q2c** | — | —（確認では宣言を作り直さない） | 確認より先に書いた `usi` への `usiok` なら、数えるだけ（エンジンは書いた順に返す）。確認の `usi` への `usiok` なら、確認の待ちに途中の `info string` を答える → 元の状態。`an_earlier_usiok_does_not_answer_a_check` | 返る先が Q1 で準備の待ちがあれば、全部に答え、返る先を Q2 にする（準備の `isready` の後に確認を頼むと、`readyok` が先に届く。`a_readyok_during_a_check_answers_the_preparation`）。無ければ — | `info string` を確認の文に足す（Q1 と同じ上限） | — | — | → Q5（`Exited`）。確認の待ちに断り | Q0 と同じ | → Q5（`Stalled`） |
| **Q3** | — | — | — | — | その探索へ流す | 通常の探索: その探索へ流す（探索は続く）。**詰み探索（`go mate`）: 最後の行として流して閉じる → Q2**（`bestmove` は来ない。来たら L7 と同じに閉じる。`a_checkmate_line_ends_a_mate_search`） | その探索へ最後の行として流して閉じる → Q2 | → Q5（`Exited`）。探索を閉じる | Q0 と同じ | → Q5（`Stalled`）。探索を閉じる |
| **Q3p** | — | — | — | — | Q3 と同じ | Q3 と同じ | Q3 と同じ（`ponderhit` の前に来た `bestmove` も同じ） | Q3 と同じ | Q0 と同じ | Q3 と同じ |
| **Q4** | — | — | — | — | 捨てる（止めた探索の行） | 通常の探索: 捨てる。**詰み探索: 止めの待ちに全部「答えた」→ Q2**（`stop` への答えが `checkmate` で来る。`a_checkmate_answers_the_stop_of_a_mate_search_only`） | 止めの待ちに全部「答えた」→ Q2 | → Q5（`Exited`）。止めの待ちに「届かない」 | Q0 と同じ | → Q5（`Stalled`）。止めの待ちに「詰まった」 |
| **Q5** | — | — | — | — | — | — | — | —（理由は変えない。kill の後の終わりは `Requested` のまま） | — | —（理由は変えない） |
| **テスト** | `an_id_line_is_collected_only_before_usiok` | `an_option_line_is_declared_only_before_usiok` | `usiok_answers_the_one_who_asked` | `readyok_answers_only_a_prepare`、`a_readyok_nobody_asked_for_changes_nothing` | `an_info_line_goes_to_whoever_is_waiting_for_it` | `a_checkmate_line_goes_only_to_a_running_search` | `a_bestmove_ends_only_the_search_it_belongs_to` | `the_end_of_the_output_answers_everyone_waiting` | `an_unreadable_line_changes_nothing` | `a_stalled_write_closes_with_its_own_reason` |

## 表: 頼まれたこと

「断る」はどれも `Err` を返し、書かない。Q5 の断りは理由で選ぶ（`UsiMachineError::Closed` が `EngineEnd` を持つ。
`who_stopped_the_engine_is_not_flattened_into_one_message`）。

|  | R1 名前の問い合わせ | R2 準備 | R3 値の確認 | R4 新しい対局 | R5 探索 | R6 ponderhit | R7 止める | R8 捨てる | R9 終局 | R10 quit | R11 kill |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Q0** | `usi` を書いて待つ。待ちが既に有れば書かずに同じ答えを待つ | Q1 と同じ。問い合わせの答えは待たない（Q0 のまま `readyok` を待つ） | Q1 と同じ → Q2c | 断る | 断る | 断る | 答えた（走っていない探索は最後の行（`bestmove`、詰み探索なら `checkmate` も）で終わっている） | — | 断る | 印を立てて `quit` を書く | → Q5（`Requested`）。待ちに全部「止めた」の断り、落とす |
| **Q1** | 覚えた答えを返す | `setoption` を並べ `isready` を書いて待つ（Q1 のまま）。待ちが既に有れば、次の `readyok` で全部に答える | `setoption` と `usi` を書く → Q2c | 断る（`readyok` の前は積まない） | 断る | 断る | 答えた | — | 断る | Q0 と同じ | → Q5（`Requested`）。準備の待ちに「止めた」の断り |
| **Q2** | 覚えた答えを返す。問い合わせずに準備したなら `usi` を書いて待つ | Q1 と同じ（**必ず** `isready` を送る） → Q1 | Q1 と同じ | `usinewgame` を書く | `position` と `go` を書き、探索の番号を返す → Q3 か Q3p | 断る | 答えた | — | `gameover` を書く | Q0 と同じ | → Q5（`Requested`）、落とす |
| **Q2c** | 覚えた答えを返す。問い合わせの前なら、確認の `usiok` で答える | 確認を諦めたと答え（`CheckGivenUp`）、Q1 と同じ → Q1 | 断る | 断る | 断る | 断る | 答えた | — | 断る | Q0 と同じ | → Q5（`Requested`）。確認の待ちに「止めた」の断り |
| **Q3** | 覚えた答えを返す。問い合わせの前で、まだ `usi` を書いていなければ断る（`usi` を書けない）。書いた `usi` の答えを待っているなら、同じ答えを待つ | 断る（探索中の `setoption` と `isready` は USI が認めない） | 断る | 断る | 断る（2本目。持ち主は前の探索の終わりを待ってから頼む。`SearchNotEnded`） | 断る（本番の探索） | `stop` を書いて待つ → Q4。番号が違えば答えた | `stop` だけを書く。待つ者は居ない → Q4 | 断る | Q0 と同じ | → Q5（`Requested`）、探索を閉じる |
| **Q3p** | Q3 と同じ | Q3 と同じ | Q3 と同じ | Q3 と同じ | Q3 と同じ | `ponderhit` を書く → Q3 | Q3 と同じ（外れた先読みを止める） | Q3 と同じ | Q3 と同じ | Q0 と同じ | Q3 と同じ |
| **Q4** | Q3 と同じ | 断る | 断る | 断る | 断る（`stop` に `bestmove` が返っていない。`SearchNotEnded`） | 断る | 同じ答えを待つ（書かない） | — | 断る（探索中の `gameover` は USI が認めない） | Q0 と同じ | → Q5（`Requested`）。止めの待ちに「届かない」、落とす |
| **Q5** | 断る。問い合わせの前に閉じたなら、閉じた理由で選ぶ（終わった回は `EndedBeforeUsiOk`、落とした回は `StoppedBeforeUsiOk`）。出力が終わった後に落とすと理由は `Requested` に上がるので、待っていた者（`EndedBeforeUsiOk`）と後から頼んだ者（`StoppedBeforeUsiOk`）で断りが違う（不変条件5。`a_kill_after_the_end_turns_the_naming_refusal_into_ours`） | 断る | 断る | 断る | 断る | 断る | 「届かない」 | — | 断る | — | 落とす（2回目は空振り）。理由は `Requested` に上がる |
| **テスト** | `identify_writes_usi_once_and_then_remembers`、`identify_after_an_early_exit_says_it_ended_before_usiok`、`naming_runs_beside_the_preparation` | `prepare_always_writes_isready` | `check_value_is_asked_only_before_a_search` | `new_game_is_written_only_when_idle` | `a_search_starts_only_when_idle` | `ponderhit_is_only_for_the_ponder_search_that_is_running` | `a_stop_waits_only_for_the_search_it_names` | `a_dropped_search_writes_stop_and_waits_for_nobody` | `game_over_is_written_only_when_idle` | `quit_marks_the_end_as_ours` | `a_kill_answers_everyone_and_then_kills` |

**R7 に「止めるものが無い」は無い。** 探索は `bestmove`（詰み探索なら `checkmate` も）か閉じることでしか終わらないので、止める前に探索が
終わっていたときも「答えた」（`Asked::Done`）になる。

## この状態機械が満たすべき不変条件

1. **書く行の順は、状態機械が出した順。** 持ち主は出た書き込みを出た順に書き、間に別の書き込みを挟まない。
   並びは各列のテストが出たことの順で見る
2. **1本のプロセスで走る探索は高々1本で、`bestmove` と、詰み探索の `checkmate` は Q3・Q3p・Q4 の探索にだけ結び付く。** 次の探索の受け手が前の探索の行を
   受け取ることは無い（`a_bestmove_ends_only_the_search_it_belongs_to`、`a_dropped_search_writes_stop_and_waits_for_nobody`）
3. **Q3・Q3p・Q4 の間、`setoption` / `isready` / `usi` / `usinewgame` / `position` / `go` / `gameover` を書かない**
   （`nothing_but_stop_ponderhit_and_quit_is_written_during_a_search`）
4. **待っている手順は必ず答えを受け取る。** 行で、出力の終わりで、詰まりで、kill で。待つ者が諦めた答えは持ち主が黙って捨てる
   （`the_end_of_the_output_answers_everyone_waiting`、`a_stalled_write_closes_with_its_own_reason`、`a_kill_answers_everyone_and_then_kills`）
5. **Q5 は吸収状態で、理由は `Requested` が他より優先する**（`closed_absorbs_every_later_input`、`who_stopped_the_engine_is_not_flattened_into_one_message`）
