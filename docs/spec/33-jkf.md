# JKF（JSON 棋譜フォーマット）

出典: https://github.com/na2hiro/json-kifu-format README「形式の定義」（Version 1.0）、スキーマ `data/specification/json-kifu-format.schema.json`

- **R-JKF-001** `moves[0]` は、開始局面のコメントを入れる要素である。`moves[n]` が n 手目になる。`initial` がなければ平手である。〔README moves・initial〕確信度 高
- **R-JKF-002** `MoveFormat` のフィールドは、すべて省略できる。コメントだけの要素もありうる。〔README MoveFormat〕確信度 中
- **R-JKF-003** `move.from` がなければ、打つ手である。〔README「移動元 打った場合はなし」〕確信度 高
- **R-JKF-004** `forks` の各分岐の最初の手は、その要素の手の**代わりに指せる手**である。次の手ではない。〔README「分岐の初手はこのforksを持つ棋譜の代替の手とする(次の手ではなく)」〕確信度 高

参考（ID を付けていない事項）:

- `move.piece` は、移動する前の駒の種類である。`promote` は、true なら成、false なら不成、省略されていればどちらでもない
- `special` の値は、CSA V2.2 の 14 語である。このクレートは `FUSENSHO` と `FUSENPAI` を独自に追加している（D1）。この2つは、JKF の標準の実装では読めない
- 座標 `x` と `y` は1〜9である。スキーマには説明だけがあり、範囲の検査はない
- このクレートが返す JKF にある `from: {x:0, y:0}` は、移動元が棋譜に書かれておらず、盤面からも決められなかったことを表す（D35）。KI2 で、反則の手の後など、局面を再現できなくなった手にだけ現れる
- スキーマの `relative` の正規表現には `^` と `$` がないため、README の定義より広い範囲の文字列を受け付ける
