# pyserver(FastAPI 試作・要約)

Rust版はそのまま稼働する。メールのワンタイムパスワード、CPU・メモリ・GPU・VRAM使用率、ローカルモデルでのコード生成。テスト4件成功。

```sh
pip install fastapi uvicorn httpx psutil
uvicorn app:app --host 127.0.0.1
```

- 環境変数: `ARUARU_ALLOWED_EMAILS` `SMTP_HOST` `SMTP_PORT` `SMTP_USER` `SMTP_PASSWORD` `SMTP_FROM` `ARUARU_MODEL_URL` `ARUARU_MODEL`
- `ARUARU_RUST_URL` を設定すると、Rust版の会話・生成・翻訳・分類・知識検索・OCRをログイン後 `/aruaru_llm.Llm/*` で中継(設定変更・テナント・導入・外部AIは中継しない。実接続は未試験)。
- 未実装: SMS、open-cpu監視(今は psutil+nvidia-smi)、RFold組込、リモート処理、各アプリ。

## 変換ミスの自動DEBUG / Auto-debug for conversion mistakes
- 集計 / report: `python convert_debug.py 変換先フォルダ`
- 修正 / fix: `python convert_debug.py DIR --fix MODULE --rust file.rs --test test.py`
- 日本語: 直し案は PC のローカルモデルが書く。文法が通り、TODO が減り、人が書いたテストに通ったときだけ残す。モデルは未設定で、実モデルでは未確認。
- English: a local model on the PC proposes the fix; kept only if it parses, has fewer TODOs and passes a human-written test. No model is set up yet, so untested with a real one. The test runs the generated code on this PC, so read it first for untrusted input.

## Web サイト / スマホアプリのひな形 / Website and phone app scaffold
- `python scaffold.py 出力先 --title "名前"`
- 日本語: HTML・CSS・JS だけの Web サイトで、スマホのホーム画面にも追加できる(PWA)。アイコン画像とストア版アプリは未対応。端末では未確認。
- English: a plain HTML/CSS/JS site that can be added to a phone home screen (PWA). No icons or store apps yet; not tried on a device.

## リポジトリの監査と依存の更新 / Repository audit and dependency update
- `python repo_audit.py DIR...`(監査)、`--fix`(更新し、`cargo test` に通った時だけ残す)
- 日本語: `cargo-audit` が必要。commit と push はしない。`--fix` は対象のコードを実行するので、信頼できるリポジトリだけに使う。定期実行と画面からの操作は未実装。
- English: needs `cargo-audit`. Never commits or pushes. `--fix` runs the repository's code, so use it only on trusted ones. No scheduling or UI yet.
- 分担 / Roles: open-sec が監査と掲載、aruaru-llm(PC)が修正。 open-sec audits and publishes; aruaru-llm on the PC fixes.
- 端末の優先順 / Device order: PC → スマホ phone → タブレット tablet → クラウド cloud (vps)。重い処理はスマホに回さない / phones take only light jobs.

## スマホの作業プログラム / Phone worker
- `ARUARU_WORKER_TOKEN=... python worker.py https://サーバー --name myphone`
- 日本語: 追加インストール不要。軽い仕事(応答確認・文法確認)だけで、受け取った内容は実行しない。https のサーバーが必要(公開サーバーは未設置で、スマホでの実行は未確認)。
- English: standard library only. Light tasks (ping, syntax check); never executes what it receives. Needs an https server (none published yet; not run on a phone).

## runo.tokyo への配備 / Deployment at runo.tokyo
- 日本語: `deploy/` のユニットで 127.0.0.1:8190 に常駐。`/` が aruaru-llm、知らない経路は前のサイト(`ARUARU_HOME_URL`)、前のトップは `/home`。毎朝6時に更新を確認し、試験に通った版だけに切り替える。SMTP 未設定の間はログインできない。
- English: runs on 127.0.0.1:8190 via the units in `deploy/`. `/` is aruaru-llm, unknown paths go to the previous site (`ARUARU_HOME_URL`), its old top page is `/home`. Checks for updates daily at 06:00 and switches only if tests pass. Login is unavailable until SMTP is configured.

## 端末の稼働確認 / Device status
**日本語**: `python worker.py https://server --name mypc --device pc` を PC・スマホで動かすと、30秒ごとに稼働を知らせます。`/aruaru.Work/Status` と画面に ○× を表示し、PC → スマホ → タブレット → クラウドの順で使います。90秒連絡がなければオフライン扱いです。自動起動の設定は未実装。
**English**: Run `python worker.py https://server --name mypc --device pc` on the PC or phone; it checks in every 30 seconds. `/aruaru.Work/Status` and the page show who is online, used in the order PC, phone, tablet, cloud. A device silent for 90 seconds counts as offline. Automatic start-up is not set up yet.

**同時分散(2026-12-30)**: 1台は一度に1件。PC が作業中なら、次の仕事はスマホ→タブレット→クラウドが同時に受け持つ。
**Simultaneous (2026-12-30)**: one job per worker at a time; while the PC is busy, the phone, then tablet, then cloud take the next job.

**LLM とマイニング(2026-12-30)**: PC の worker を `--llm` で起動すると `llm` の仕事をこの PC のモデルだけで処理。`--miner-command "open-mining run -- <マイナー> ..."` を持ち主が指定した PC だけが `mining`(start/stop/status)を受ける。命令はサーバーから変えられない。スマホ・タブレット・ウェブの訪問者はマイニングしない。実モデル・実マイナーでは未試験。
**LLM and mining**: start the PC worker with `--llm` to answer `llm` jobs with the local model only. Only a PC whose owner passed `--miner-command "open-mining run -- <miner> ..."` takes `mining` jobs (start/stop/status); the server cannot change the command. Phones, tablets and web visitors never mine. Not yet tried with a real model or miner.

## スマホ・タブレットの通信と許可 / Connections and permission
**日本語**: `worker.py` は接続を自動で判別します(PCとUSB直結・Wi-Fi・Bluetooth・モバイル通信)。モバイル通信と判別できない接続は、その接続に切り替わるたびに(起動のたびにも)許可を聞き、保存しません。Wi-Fi・Bluetooth・USBは最初の1回だけです(`~/.aruaru-consent.json`)。14言語を画面いっぱいに表示し、許可がなければ何も送りません。画面は Termux などの端末画面です。実機は未確認。
**English**: `worker.py` detects the connection (USB to the PC, Wi-Fi, Bluetooth, mobile data). On mobile data or an unknown connection it asks each time the device goes onto it (and on each start) and does not save the answer; Wi-Fi, Bluetooth and USB are asked once (`~/.aruaru-consent.json`). The question fills the terminal screen in 14 languages, and nothing is sent without a yes. Not yet tried on a real device.

## チャットと高速化 / Chat and acceleration (2026-12-30)
**日本語**: `POST /aruaru.Chat/Send`(ログイン必須)で、履歴つきの会話と文字ファイルの添付ができます(返事はローカルのモデルだけ)。`ARUARU_RFASTAPI=1` を設定し RFastAPI を入れると経路照合を高速化します(テスト31件は有効・無効とも成功。速度差は未測定)。RMojo への変換は未完成: `fastapi2mojo.py` は `import hmac` で止まり、`dispatch.py`・`consent.py`・`convert_debug.py` は `rmojo run` で動きません。
**English**: `POST /aruaru.Chat/Send` (login required) offers chat with history and text attachments, answered by the local model only. With `ARUARU_RFASTAPI=1` and RFastAPI installed, route matching is accelerated (31 tests pass with and without it; speed not measured). RMojo conversion is not done: `fastapi2mojo.py` stops at `import hmac`, and `dispatch.py`, `consent.py`, `convert_debug.py` do not run under `rmojo run`.

## サイト・アプリ作成 / Project builder (2026-12-30)
**日本語**: `POST /aruaru.Project/Build`(ログイン必須)で、依頼と今のファイルから HTML・CSS・JavaScript(スマホ用は PWA)一式を作り、隔離した枠で確認し、ZIP で保存できます。サーバーは生成物を実行も保存もしません。テストは偽のモデルで実施。使うにはローカルのモデルサーバーが必要で、2026-12-30 時点の VPS にはありません(メモリ 1.7GB)。
**English**: `POST /aruaru.Project/Build` (login required) builds a set of HTML, CSS and JavaScript files (PWA for phones) from a request and the current files, previews them in an isolated frame and offers a ZIP. The server neither runs nor stores the output. Tested with a fake model. It needs a local model server, which the VPS (1.7 GB RAM) did not have on 2026-12-30.

## 無料利用 / Free public use (2026-12-30)
**日本語**: `POST /aruaru.Public/Ask` はログイン不要の作成・相談です。運営者の PC のワーカー(合言葉 `ARUARU_WORKER_TOKEN` とローカルのモデルが必要)がオンラインのときだけ動き、回数制限があります。文章を作るだけで、実行やファイル操作はしません。
**English**: `POST /aruaru.Public/Ask` builds or answers without login. It works only while the operator's PC worker (needs `ARUARU_WORKER_TOKEN` and a local model) is online, and is rate limited. It only generates text; nothing is executed.

## ログインとパソコン接続 / Login and connecting the PC (2026-12-30)
**日本語**: SMTP(`SMTP_HOST` `SMTP_PORT` `SMTP_USER` `SMTP_PASSWORD` `SMTP_FROM`)を設定すると、誰でも email とワンタイムパスワードで60分ログインできます(設定するまではログインなし)。管理の操作は `ARUARU_ALLOWED_EMAILS` の持ち主だけ。同時利用は `ARUARU_MAX_USERS`(既定5)まで、または PC のメモリ・VRAM が90%以上で満員。PC は `worker.py https://サーバー --name pc --device pc --llm`(合言葉 `ARUARU_WORKER_TOKEN`、ローカルのモデルが応答するときだけ作成を受ける)。
**English**: With SMTP configured, anyone can log in for 60 minutes with an e-mail one-time password (no login until then). Owner functions are limited to `ARUARU_ALLOWED_EMAILS`. It is full at `ARUARU_MAX_USERS` (default 5) sessions or when the PC's memory or VRAM is 90% used. Connect the PC with `worker.py https://server --name pc --device pc --llm` (`ARUARU_WORKER_TOKEN`; jobs are accepted only while a local model answers).

## VS Code 拡張 / VS Code extension (2026-12-30)
**日本語**: `/download/install-vscode.bat`(Windows)または `/download/aruaru-llm.vsix`。チャット、選択範囲の相談、複数ファイル・フォルダー添付、参考資料、教室モード、名前を付けて保存・削除、確認してから書き込み。違反チェッカー(`checker.js`)が無いと動きません。チェッカーは言葉の一致による簡易確認で、著作権や違法性の完全な判定はできません。実際の VS Code では未確認。
**English**: Install with `/download/install-vscode.bat` (Windows) or `/download/aruaru-llm.vsix`. Chat, ask about a selection, attach files and folders, reference notes, teaching mode, save/delete named projects, confirm before writing. It does not run without the checker (`checker.js`), a keyword check that cannot fully judge copyright or legality. Not yet tried in a real VS Code.
