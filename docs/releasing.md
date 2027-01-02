# 版を出す手順

oxshogi の版を crates.io と npm に出す手順。版を出す人が、上から順に進める。

**全体の形:** 4つの crate（`oxshogi`・`oxshogi-usi`・`oxshogi-book`・`oxshogi-wasm`）と npm のパッケージ `oxshogi` は同じ版で、タグ `vX.Y.Z` を1つ打って出す。
タグを push すると、CI が検査を流し、npm のパッケージの tgz を作って下書きの Release に添付する。crates.io と npm へ出すのと、Release を公開するのは人がする。
決めた理由は [decisions.md](decisions.md) の「版の付け方と出す手順を決めたこと」にある。

## 出す物

- crates.io: `oxshogi`・`oxshogi-usi`・`oxshogi-book`。ライブラリのソース、README、`LICENSE`、`NOTICE.md`
- npm: `oxshogi`。`oxshogi-wasm` を WebAssembly にした JS・型・`.wasm`、README、`LICENSE`、`NOTICE.md`、`THIRD-PARTY-NOTICES.md`
- GitHub の Release: `vX.Y.Z`。本文は変更の記録の節で、npm と同じ tgz とその sha256 を添付する

`oxshogi-wasm` は crates.io に出さない。npm のパッケージを作るための crate で、Rust の利用者は `oxshogi` を直に使う。

## 版の決め方

0.x の間は Cargo の慣例に従う。

- 壊す変更（公開の名前を消す・変える、振る舞いを変える）を含むなら、`0.MINOR` を上げる（0.1.3 → 0.2.0）
- 足しただけ、直しただけなら、`0.x.PATCH` を上げる（0.1.3 → 0.1.4）

npm の `^0.1.0` も `<0.2.0` と読むので、同じ約束になる。

## 人がする手順

### 1. 版を上げる PR を出す

ブランチ `chore/release-vX.Y.Z` で、次を変える。

- ルートの `Cargo.toml` の `[workspace.package]` の `version` と、`[workspace.dependencies]` の `oxshogi` の `version` を、新しい版にする。crate ごとの `Cargo.toml` は変えない
- `Cargo.lock` を更新する（`cargo update -w`）
- `CHANGELOG.md` に節 `## X.Y.Z（YYYY-MM-DD）` を足す。前のタグから main に入った PR（`git log --oneline vA.B.C..origin/main`）を、「壊す変更」「足したもの」「直したもの」に分けて書く。この節が Release の本文になる

v0.1.0 のときだけ、加えて次を変える。

- `crates/oxshogi`・`crates/oxshogi-usi`・`crates/oxshogi-book` の `Cargo.toml` から、`publish = false` の行と、その上のコメントの行を消す
- `CHANGELOG.md` の「まだ出した版は無い。」の行を消す
- README の「公開していない」という文を、入れ方（`cargo add oxshogi`、`npm install oxshogi`）に替える

手元で次を通す。

```bash
bash scripts/release-check.sh vX.Y.Z /dev/null   # 版・タグ・CHANGELOG.md の節
bash scripts/verify.sh
bash scripts/check-package.sh
bash scripts/check-minimal-versions.sh
bash scripts/pack-wasm.sh
```

PR の CI が通ったら、出す workflow を、タグを打たずにこのブランチで流す。Release は作られない。tgz は workflow の成果物に置かれる。

```bash
gh workflow run release.yml --ref chore/release-vX.Y.Z
```

### 2. マージしてタグを打つ

PR を squash でマージした後、マージでできた main の commit にタグを打って push する。`origin/main` を指すと、間に別の PR がマージされたとき、別の commit に打ってしまう。

```bash
git fetch origin
commit=$(gh pr view <PR の番号> --json mergeCommit --jq .mergeCommit.oid)
git tag -a vX.Y.Z -m vX.Y.Z "$commit"
git push origin vX.Y.Z
```

CI（`Release` の workflow）が検査を流し、下書きの Release を作る。落ちたら Release は作られない。直す PR を出し、手元と origin のタグを消してから打ち直す（`git tag -d vX.Y.Z`、`git push origin :refs/tags/vX.Y.Z`）。

### 3. 下書きの Release を見る

GitHub の Release の画面で、`vX.Y.Z` の下書きを開き、次を見る。

- 本文が `CHANGELOG.md` の節と同じ
- `oxshogi-X.Y.Z.tgz` と `SHA256SUMS` が添付されている

### 4. crates.io に出す

タグの commit で出す。初めて出す人は、先に `cargo login` で crates.io の token を入れる。

```bash
git switch --detach vX.Y.Z
cargo publish --locked -p oxshogi -p oxshogi-usi -p oxshogi-book
```

cargo は依存の順（`oxshogi` が先）に出す。

### 5. npm に出す

CI が作って Release に添付した tgz を、そのまま出す。手元でビルドし直さない。初めて出す人は、先に `npm login` する。
npm は公開のたびに本人の2段階認証を求める。公開の前に、本人が自分のターミナルで認証し、`npm publish` もそこで流す。AI に任せると、ここで止まる。

```bash
gh release download vX.Y.Z --pattern 'oxshogi-*.tgz' --pattern SHA256SUMS --dir /tmp/oxshogi-vX.Y.Z
cd /tmp/oxshogi-vX.Y.Z
shasum -a 256 -c SHA256SUMS
npm publish oxshogi-X.Y.Z.tgz --access public
```

### 6. Release を公開する

```bash
gh release edit vX.Y.Z --draft=false --repo Rioh1118/oxshogi
```

## 道具がすること

- PR ごと: `.github/workflows/ci.yml` の job `WASM package` が npm の tgz まで作り、空のパッケージに入れて型と呼び出しを見る。job `Crate package` が crate のパッケージの dry-run を流す
- タグの push と、手で起こしたとき: `.github/workflows/release.yml` が、下のスクリプトと `scripts/verify.sh` を全部流す。タグのときだけ、下書きの Release を作って tgz を添付する

スクリプトのそれぞれが見ることは、各スクリプトの冒頭にある。

- `scripts/release-check.sh`: 全部の crate の版がそろい、タグが `v<版>` で、`CHANGELOG.md` に節がある
- `scripts/check-package.sh`: crates.io のパッケージが作れて、上限を下回り、`LICENSE` と `NOTICE.md` を含み、`rust-version` の rustc で組める
- `scripts/check-minimal-versions.sh`: `Cargo.toml` に書いた依存の下限の版でライブラリが組める
- `scripts/pack-wasm.sh`: npm の tgz を作り、別のパッケージに入れて読める
- `scripts/wasm-third-party-notices.mjs`: `.wasm` に組み込んだ Rust の crate の著作権の表示（`THIRD-PARTY-NOTICES.md`）を作る

## 取り込む側の書き方

Rust（`Cargo.toml`）:

```toml
[dependencies]
oxshogi = "0.1.0"
oxshogi-book = "0.1.0"
```

JS（`package.json`）:

```json
"dependencies": {
  "oxshogi": "0.1.0"
}
```

npm を通さずに取り込むなら、公開した Release に添付した tgz の URL を指せる。下書きの間は、この URL から落とせない。

```json
"oxshogi": "https://github.com/Rioh1118/oxshogi/releases/download/vX.Y.Z/oxshogi-X.Y.Z.tgz"
```

Rust と JS で同じ版を使う。JKF などの形が、両方で同じになる。

## CI から crates.io と npm へ出すようにするとき

v0.1.0 の後、次の版の前に、人が次を設定する。設定した後、`release.yml` に `cargo publish` と `npm publish` の job を足す。

- crates.io: 3つの crate のそれぞれで、信頼された公開（GitHub Actions のリポジトリ `Rioh1118/oxshogi`、workflow `release.yml`）を足す
- npm: パッケージ `oxshogi` で、同じく信頼された公開を足す

どちらも secrets を置かずに済む。設定の手順は、設定するときに crates.io と npm の文書で見る。
