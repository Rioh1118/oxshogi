# 状態遷移表: エンジン1本との USI のやりとり

`oxshogi-usi` の `machine` モジュールにある状態機械 `UsiMachine` の、状態と入力の全部の組み合わせを示す。
`UsiMachine` は、エンジンのプロセス1本と USI でやりとりするときの状態を持つ。

`UsiMachine` は、**プロセス、標準入出力、時計、非同期の実行環境を持たない**。それらは、`UsiMachine` を使う側（以下「持ち主」）が持つ。
obs-shogi では、プロセスを起動し、タスク1本で処理を回すアクターが持ち主になる。持ち主は次の2つを行う。

- エンジンの出力した行と、手順のリクエストを、着いた順に `UsiMachine` へ渡す
- `UsiMachine` が出した動作（`Effect`）を、出た順に実行する

## 出典

この文書は、obs-shogi の `docs/state-transitions/engine.md` の節「1本のプロセスの USI の状態」（版 `62c800cd`）を写し、この crate の
名前に合わせたもの。obs-shogi は MIT ライセンスで、著作権は Rioh1118（`NOTICE.md`）。

表のセルのうち Q0/L5、Q2c/L3、Q2c/L4、Q3/R1、Q5/R1 は、写した後に直した（`docs/decisions.md` の「エンジン1本との USI の手順を
状態機械にすること」）。次の3つは、プロセスを起動する obs-shogi の側にあるため、写していない。

- 「台本:」の欄。台本どおりに答えるエンジンを実際のプロセスとして動かし、同じ経路を通るテストを指す
- 対局の受入テスト（U0:T1 など）への参照
- 節「アクターとハンドル」と「載せ替えの前に要るテスト」

## テスト

**表の列ごとに1本のテストがあり、その列の全部のセルを検査する。** テストの名前は、各表の「テスト」の行に書く。どれも
`crates/oxshogi-usi/src/machine/tests.rs` にある。1本のテストは、8つの状態（Q0〜Q5）を全部作って同じ入力を渡し、出た動作と、
移った先の状態を比べる。

`crates/oxshogi-usi/src/machine/model.rs` は、この表から作った小さなモデルと `UsiMachine` に同じ入力の列を渡し、動作を比べる。
答えがチケットごとに1回だけ届くことと、閉じたときに待っていた全員が答えを受け取ること（不変条件4）も検査する。

## 状態

| 記号 | 状態 | `machine.rs` の `State` と `Naming` |
| --- | --- | --- |
| **Q0** | 名前の問い合わせの前 | `Unready` で、`Naming::Collecting`。起動した直後の状態 |
| **Q1** | 準備前 | `Unready` で、名前の問い合わせが終わっている。`isready` を書いたか（準備のチケットがあるか）は問わない |
| **Q2** | 待機 | `Idle` |
| **Q2c** | 値の確認中 | `Checking`。Q1 か Q2 から入り、確認の `usiok` を待つ。届いたら元の状態に戻る |
| **Q3** | 探索中 | `Searching`（`ponder` が偽）。本番の探索1本が走り、最後の行を待っている |
| **Q3p** | 先読み中 | `Searching`（`ponder` が真）。`go ponder` の探索1本が走っている |
| **Q4** | 止め待ち | `Stopping`。`stop` を書いたが、探索の最後の行が届いていない |
| **Q5** | 閉じた | `Closed`。ほかの状態には移らない（**吸収状態**）。理由は `EngineEnd` の `Requested`、`Exited`、`Stalled` のどれか |

- 探索の「最後の行」は `bestmove`。詰み探索（`go mate`）では `checkmate` も最後の行になる
- Q4 は、**待つ側が諦めても変わらない**。時計を持たないため、待つ時間の上限は持ち主が決める
- Q5 の理由は、`Requested` がほかの理由より優先する
- Q0 から値の確認を始めることもできる。確認の `usiok` で名前も決まるので、戻る先は Q1 になる。名前がなければ Q0 に戻る

**名前の問い合わせは、準備とは別に進む**（`Naming`）。名前を返さずに準備を終えるエンジンも、探索できる。その場合は Q2〜Q4 でも
問い合わせの前のままになり、`id` と `option` の行も、どの状態でも集め続ける。このときに名前を問い合わせると、次のようになる。

- Q2: `usi` を書く
- Q2c: 確認の `usiok` を待つ
- Q3、Q3p、Q4: 断る（不変条件3）

## 入力

| 記号 | 入力 | 渡す関数 |
| --- | --- | --- |
| **L1** | `id name`、`id author` | `on_line` |
| **L2** | `option` の行 | `on_line`。読めない行も、設定の定義を集める側（`declared.rs`）が数える |
| **L3** | `usiok` | `on_line` |
| **L4** | `readyok` | `on_line` |
| **L5** | `info`（`info string` を含む） | `on_line` |
| **L6** | `checkmate` | `on_line`。読めない `checkmate` の行も、`MateAnswer::Unreadable` として受け取る |
| **L7** | `bestmove` | `on_line` |
| **L8** | 出力の終わり | `on_output_end`。標準出力の終わりか、読み取りの失敗。持ち主が判定する |
| **L9** | 読めない行 | `on_line` |
| **W1** | 書き込みが詰まった | `on_write_stalled`。時間の上限は持ち主が持つ |
| **R1** | 名前の問い合わせ | `identify` |
| **R2** | 準備（`setoption` を並べて `isready`） | `prepare` |
| **R3** | 値の確認（`setoption` と `usi`） | `check_value` |
| **R4** | 新しい対局（`usinewgame`） | `new_game` |
| **R5** | 探索（`position` と `go`） | `search` |
| **R6** | `ponderhit` | `ponderhit` |
| **R7** | 止める | `stop` |
| **R8** | 答えを待たずに探索をやめる | `drop_search` |
| **R9** | 終局（`gameover`） | `game_over` |
| **R10** | `quit` | `quit` |
| **R11** | 強制終了 | `kill` |

## 表: 受けた行と書き込み

- `—` は、何もしない（行は捨てる）
- `→` は、移る先の状態。書いていなければ、状態は変わらない
- 「待ち」は、答えを待っているリクエスト
- L1〜L3 の列の Q2〜Q4 は、名前の問い合わせが終わっている場合を示す。終わっていなければ、Q0 と同じように集めて答える

|  | L1 id | L2 option | L3 usiok | L4 readyok | L5 info | L6 checkmate | L7 bestmove | L8 出力の終わり | L9 読めない行 | W1 詰まった |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Q0** | 名前と作者を集める | 定義を集める（注1） | 名前があれば、覚えて答える → Q1。なければ `NoIdName` で断り、集め直す | 準備の待ちがなければ —。あれば Q1 と同じ（注2） | 準備の待ちがなければ —。あれば Q1 と同じ | — | — | 問い合わせの待ちに「`usiok` の前に終わった」→ Q5（`Exited`） | —（注3） | → Q5（`Stalled`） |
| **Q1** | — | —（集め終わっている） | — | 準備の待ちがなければ —。あれば、全部に途中の `info string` を答える → Q2 | `info string` を準備の待ちの文に加える（注4） | — | — | 準備の待ちに「準備の前に終わった」→ Q5（`Exited`） | Q0 と同じ | → Q5（`Stalled`） |
| **Q2** | — | — | — | — | — | — | 頼んでいない `bestmove`。捨てて記録する | → Q5（`Exited`） | Q0 と同じ | → Q5（`Stalled`） |
| **Q2c** | — | —（確認では集め直さない） | 確認の `usi` への答えなら、途中の `info string` を確認の待ちに答える → 元の状態。先に書いた `usi` への答えなら、数えるだけ（注5） | 戻る先が Q1 で準備の待ちがあれば、全部に答え、戻る先を Q2 にする（注6）。なければ — | `info string` を確認の文に加える（注4） | — | — | 確認の待ちを断る → Q5（`Exited`） | Q0 と同じ | → Q5（`Stalled`） |
| **Q3** | — | — | — | — | その探索へ流す | 通常の探索: その探索へ流す（探索は続く）。**詰み探索: 最後の行として流して閉じる → Q2**（注7） | その探索へ最後の行として流して閉じる → Q2 | 探索を閉じる → Q5（`Exited`） | Q0 と同じ | 探索を閉じる → Q5（`Stalled`） |
| **Q3p** | — | — | — | — | Q3 と同じ | Q3 と同じ | Q3 と同じ（`ponderhit` の前に来た `bestmove` も同じ） | Q3 と同じ | Q0 と同じ | Q3 と同じ |
| **Q4** | — | — | — | — | 捨てる（止めた探索の行） | 通常の探索: 捨てる。**詰み探索: 止めの待ちの全部に「答えた」→ Q2**（注8） | 止めの待ちの全部に「答えた」→ Q2 | 止めの待ちに「届かない」→ Q5（`Exited`） | Q0 と同じ | 止めの待ちに「詰まった」→ Q5（`Stalled`） |
| **Q5** | — | — | — | — | — | — | — | —（理由は変えない。強制終了の後の終わりは `Requested` のまま） | — | —（理由は変えない） |
| **テスト** | `an_id_line_is_collected_only_before_usiok` | `an_option_line_is_declared_only_before_usiok` | `usiok_answers_the_one_who_asked` | `readyok_answers_only_a_prepare`、`a_readyok_nobody_asked_for_changes_nothing` | `an_info_line_goes_to_whoever_is_waiting_for_it` | `a_checkmate_line_goes_only_to_a_running_search` | `a_bestmove_ends_only_the_search_it_belongs_to` | `the_end_of_the_output_answers_everyone_waiting` | `an_unreadable_line_changes_nothing` | `a_stalled_write_closes_with_its_own_reason` |

- 注1: 数は `MAX_OPTIONS`、合計のバイト数は `MAX_DECLARED_BYTES` を上限にする。テストは `declared.rs` の
  `declared_options_are_kept_only_while_open` など
- 注2: 名前の問い合わせの前のまま準備を終える。移る先は、問い合わせの前の印が付いた Q2 になる
- 注3: 読めない行を数え、間引いて記録するのは持ち主。時計が要るため
- 注4: 集める文は、合計 `MAX_INFO_STRING_BYTES` まで。超えた文は捨て、答えの前に、捨てた数を記録に残す。テストは
  `info_strings_while_waiting_stop_at_the_limit`
- 注5: エンジンは、書いた順に答える。テストは `an_earlier_usiok_does_not_answer_a_check`
- 注6: 準備の `isready` の後に値の確認を頼むと、`readyok` が確認の `usiok` より先に届く。テストは
  `a_readyok_during_a_check_answers_the_preparation`
- 注7: この後に `bestmove` は来ない。`checkmate` の代わりに `bestmove` が来たら、L7 と同じように閉じる。テストは
  `a_checkmate_line_ends_a_mate_search`
- 注8: `stop` への答えが `checkmate` で来る。テストは `a_checkmate_answers_the_stop_of_a_mate_search_only`

閉じるとき（L8、W1、R11）は、次の2つが全部の状態に当てはまる。

- 表に書いた待ちのほかにも待ちがあれば、全部に答える。たとえば、Q0 と Q2c には、準備の待ちが残っていることがある
- `quit` を書いた後（R10）の L8 では、理由が `Exited` ではなく `Requested` になる。問い合わせ、準備、確認の待ちには、
  「止めた」と断る

## 表: 頼まれたこと

「断る」は、どれも `Err` を返し、何も書かない。Q5 では、閉じた理由に応じて断る。`UsiMachineError::Closed` が `EngineEnd` を持つ
（`who_stopped_the_engine_is_not_flattened_into_one_message`）。

|  | R1 名前の問い合わせ | R2 準備 | R3 値の確認 | R4 新しい対局 | R5 探索 | R6 ponderhit | R7 止める | R8 やめる | R9 終局 | R10 quit | R11 強制終了 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Q0** | `usi` を書いて待つ。すでに待ちがあれば、書かずに同じ答えを待つ | Q1 と同じ。問い合わせの答えは待たない（Q0 のまま `readyok` を待つ） | Q1 と同じ → Q2c | 断る | 断る | 断る | 答えた（注1） | — | 断る | 印を立てて `quit` を書く | 待ちの全部に「止めた」と断り、落とす → Q5（`Requested`） |
| **Q1** | 覚えた答えを返す | `setoption` を並べ、`isready` を書いて待つ（Q1 のまま）。すでに待ちがあれば、次の `readyok` で全部に答える | `setoption` と `usi` を書く → Q2c | 断る（`readyok` の前には溜めない） | 断る | 断る | 答えた | — | 断る | Q0 と同じ | 準備の待ちに「止めた」と断り、落とす → Q5（`Requested`） |
| **Q2** | 覚えた答えを返す。問い合わせずに準備したなら、`usi` を書いて待つ | Q1 と同じ（**必ず** `isready` を書く）→ Q1 | Q1 と同じ | `usinewgame` を書く | `position` と `go` を書き、探索の番号を返す → Q3 か Q3p | 断る | 答えた | — | `gameover` を書く | Q0 と同じ | 落とす → Q5（`Requested`） |
| **Q2c** | 覚えた答えを返す。問い合わせの前なら、確認の `usiok` で答える | 確認の待ちに、確認をやめたと答え（`CheckGivenUp`）、Q1 と同じ → Q1 | 断る | 断る | 断る | 断る | 答えた | — | 断る | Q0 と同じ | 確認の待ちに「止めた」と断り、落とす → Q5（`Requested`） |
| **Q3** | 覚えた答えを返す。問い合わせの前なら、注2 | 断る（USI は探索中の `setoption` と `isready` を認めない） | 断る | 断る | 断る（`SearchNotEnded`。注3） | 断る（本番の探索） | `stop` を書いて待つ → Q4。番号が違えば「答えた」 | `stop` だけを書き、待ちを作らない → Q4。番号が違えば — | 断る | Q0 と同じ | 探索を閉じ、落とす → Q5（`Requested`） |
| **Q3p** | Q3 と同じ | Q3 と同じ | Q3 と同じ | Q3 と同じ | Q3 と同じ | `ponderhit` を書く → Q3。番号が違えば断る | Q3 と同じ（外れた先読みを止める） | Q3 と同じ | Q3 と同じ | Q0 と同じ | Q3 と同じ |
| **Q4** | Q3 と同じ | 断る | 断る | 断る | 断る（`SearchNotEnded`。`stop` に最後の行が返っていない） | 断る | 書かずに同じ答えを待つ。番号が違えば「答えた」 | — | 断る（USI は探索中の `gameover` を認めない） | Q0 と同じ | 止めの待ちに「届かない」と答え、落とす → Q5（`Requested`） |
| **Q5** | 断る（注4） | 断る | 断る | 断る | 断る | 断る | 「届かない」 | — | 断る | — | 落とす（2回目は、することがない）。理由は `Requested` に変わる |
| **テスト** | `identify_writes_usi_once_and_then_remembers`、`identify_after_an_early_exit_says_it_ended_before_usiok`、`naming_runs_beside_the_preparation` | `prepare_always_writes_isready` | `check_value_is_asked_only_before_a_search` | `new_game_is_written_only_when_idle` | `a_search_starts_only_when_idle` | `ponderhit_is_only_for_the_ponder_search_that_is_running` | `a_stop_waits_only_for_the_search_it_names` | `a_dropped_search_writes_stop_and_waits_for_nobody` | `game_over_is_written_only_when_idle` | `quit_marks_the_end_as_ours` | `a_kill_answers_everyone_and_then_kills` |

- 注1: 走っていない探索は、最後の行ですでに終わっている
- 注2: まだ `usi` を書いていなければ断る。探索中は `usi` を書けないため。書いた `usi` の答えを待っているなら、同じ答えを待つ
- 注3: 2本目の探索になる。持ち主は、前の探索の終わりを待ってから頼む
- 注4: 問い合わせが終わる前に閉じたなら、断りは閉じた理由で変わる
  - エンジンが終わったなら `EndedBeforeUsiOk`、呼び出し側が落としたなら `StoppedBeforeUsiOk`
  - 出力が終わった後に落とすと、理由が `Requested` に変わる（不変条件5）。そのため、終わる前から待っていた側は `EndedBeforeUsiOk`、
    落とした後に頼んだ側は `StoppedBeforeUsiOk` を受け取る。テストは
    `a_kill_after_the_end_turns_the_naming_refusal_into_ours`

**R7 は「止めるものがない」とは答えない。** 探索は、最後の行が届くか、閉じることでしか終わらない。そのため、止める前に探索が
終わっていた場合も「答えた」（`Asked::Done`）になる。

## この状態機械が満たすべき不変条件

1. **命令は、状態機械が出した順に書かれる。** 持ち主は、出た書き込みを順に書き、間に別の書き込みを挟まない。
   出る順は、各列のテストが検査する
2. **1本のプロセスで走る探索は、多くても1本。** `bestmove` と、詰み探索の `checkmate` は、Q3、Q3p、Q4 の探索だけに結び付く。
   前の探索の行が、次の探索に届くことはない
   （`a_bestmove_ends_only_the_search_it_belongs_to`、`a_dropped_search_writes_stop_and_waits_for_nobody`）
3. **Q3、Q3p、Q4 の間は、`setoption`、`isready`、`usi`、`usinewgame`、`position`、`go`、`gameover` を書かない**
   （`nothing_but_stop_ponderhit_and_quit_is_written_during_a_search`）
4. **待っているリクエストは、必ず答えを受け取る。** 答えは、行、出力の終わり、書き込みの詰まり、強制終了のどれかで出る。
   待つ側が諦めた後に出た答えは、持ち主が捨てる
   （`the_end_of_the_output_answers_everyone_waiting`、`a_stalled_write_closes_with_its_own_reason`、
   `a_kill_answers_everyone_and_then_kills`）
5. **Q5 は吸収状態で、理由は `Requested` がほかより優先する**
   （`closed_absorbs_every_later_input`、`who_stopped_the_engine_is_not_flattened_into_one_message`）
