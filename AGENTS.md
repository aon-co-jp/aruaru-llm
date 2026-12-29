# aruaru-llm AGENTS

**日本語**: 作業前に `DIGEST.md` を読む。詳しい決まりは `CLAUDE.md` と `POLICY.md`。
**English**: Read `DIGEST.md` first; detailed rules are in `CLAUDE.md` and `POLICY.md`.

## aruaru-llm の目標と Web 開発の進め方 (2026-12-29 追記) / Goals and web workflow
**日本語(目標・未達を含む)**
- Google と GitHub で調査しながら、ChatGPT や Codex に似たオープンソース版の良い所を取り入れる(ハイブリッド)。取り込む前にライセンスを確認する。
- PC・タブレット・スマホ対応の Web サイト、スマホアプリ、組み込みアプリ、デバイスドライバー、OS の自動開発と自動 DEBUG。Claude や Codex が無くても使えることを目指す。
- 上達は自動の合否判定で測る。最初の課題: お知らせ欄の追加、動画一覧ページ、検索・翻訳欄、壊れたページの修理。
- Web サイト: 素人が触るのは HTML・CSS・一部の JavaScript だけ。Python を直したら RMojo(+RFastAPI)と結果を比べ、完全に一致するまで公開は Python 版。
**English (goals, not all achieved)**
- Research with Google and GitHub and combine the strengths of open-source tools similar to ChatGPT and Codex; check licences first.
- Build and debug websites (PC, tablet, phone), phone apps, embedded apps, device drivers and operating systems, without needing Claude or Codex.
- Measure progress by automated pass/fail tasks: add a news block, a video list page, search and translation boxes, repair a broken page.
- Websites: amateurs edit only HTML, CSS and some JavaScript. After a Python change, compare with RMojo (+RFastAPI); publish the Python version until they match exactly.

## aruaru-llm の運用 (2026-12-29 追記) / Running aruaru-llm
**日本語**: aruaru-llm は VPS で1つだけ動かし(非同期・マルチスレッド)、open-sec・pl2pl・各サイトで共用する(分身の術でメモリ節約)。公開ページ https://easy-web.tokyo/aruaru-llm で翻訳と検索を試せる。入口 `/aruaru-api/` は easy-web.tokyo だけにあり(aruaru.tokyo・audiocafe.tokyo はただのホームページなので置かない)、回数制限つき(全サイト合計)で翻訳と検索だけ。デスクトップ版は Windows と Linux(v0.2.7)。macOS 版、公開チャット、open-sec・pl2pl との自動接続は未実装。
**English**: One async, multi-threaded aruaru-llm instance on the VPS is shared by open-sec, pl2pl and the sites to save memory. Try translation and search at https://easy-web.tokyo/aruaru-llm. The `/aruaru-api/` entry exists only on easy-web.tokyo (aruaru.tokyo and audiocafe.tokyo are plain homepages and do not use it), rate limited (shared total), translation and search only. Desktop builds: Windows and Linux (v0.2.7). Not yet: macOS, public chat, automatic use from open-sec and pl2pl.

## 段取り表と開発依頼機能の設計 (2026-12-29) / Work plan and remote development design

**日本語**(設計のみ。未実装)

進め方: 同時に進めるのは1件。各件は合格条件を先に書き、自動試験が通ったら commit・push。ビルドと試験は手元の PC(VPS で Rust はビルドしない)。公開・配備・削除は了承後。

| 段階 | 内容 | 合格条件 |
|---|---|---|
| 0 未確認の確認 | 公開ページの翻訳・検索ボタンをブラウザーで確認、翻訳の品質(「こんにちは」→「Hello to」)、/pl2pl/demo の転送先、Cloudflare を実アカウントで確認、open-sec 台帳の GitHub 反映 | 各件に「確認済み/不具合」を記録 |
| 1 設計 | 下の開発依頼機能の権限・画面・失敗時の戻し方 | 利用者が了承 |
| 2 ひな形 | スマホから依頼を登録 → PC の作業役が受け取り、結果を返す(読み取りのみ) | 依頼と結果がスマホに表示される |
| 3 基本 | GitHub の作業ブランチへ自動で書き込み、試験し、差分を表示 | お知らせ欄の修正が試験に合格 |
| 4 応用 | 承認1回で main へ取り込み、VPS は自分で取得して反映。失敗時は前の版へ戻す | 反映と戻しの両方を試験 |
| 5 発展 | pl2pl 変換の自動 DEBUG、添付ファイル、Android/iOS アプリ化 | 課題ごとの自動試験 |

開発依頼機能の設計:
- 画面はまず Web 版1つ(PC・タブレット・スマホ共通、ホーム画面に追加できる形)。端末アプリは段階5。
- 流れ: スマホ/Web → aruaru-llm(VPS、依頼の受付だけ)→ PC の作業役(取りに行く方式、ビルドと試験)→ GitHub の作業ブランチ → 承認 → main → VPS が取得。
- VPS の SSH 鍵は Web に置かない。GitHub は対象リポジトリだけに限った権限のトークン。鍵とトークンは表示・記録・AI 送信をしない。
- ログインと2段階認証が必須。main への取り込み・配備・削除は毎回承認。作業ブランチへの書き込みと試験は自動。
- 未決: コードを書くモデル。今の aruaru-llm は実用的なコードを書けない。(a) PC で動く大きめのローカルモデル、(b) 利用者自身の外部 API キー、のどちらを使うか。

**English** (design only, not implemented)

One item at a time, pass condition first, commit and push once automated tests pass; build and test on the local PC (no Rust builds on the VPS); publish, deploy and delete only after approval. Stages: 0 verify open items (web demo buttons, translation quality, /pl2pl/demo redirect, Cloudflare with a real account, open-sec ledger on GitHub), 1 design, 2 prototype (phone files a request, a PC worker returns a read-only result), 3 basic (worker writes to a GitHub work branch, tests, shows the diff), 4 applied (one approval merges to main, the VPS pulls, rollback on failure), 5 advanced (pl2pl auto debug, attachments, Android/iOS apps).

Remote development: one web app first. Phone/web → aruaru-llm on the VPS (queue only) → PC worker (pulls jobs) → work branch → approval → main → VPS pulls. No VPS SSH key in the web app; repo-limited GitHub token; never show, log or send secrets to AI; login with 2FA; approval for merge, deploy and delete. Open decision: which model writes code (a larger local model on the PC, or the user's own external API key), since aruaru-llm cannot yet write useful code.

**追記 2026-12-29**: open-easy-web に Cloudflare の動的DNS(自分のドメインの A/AAAA 更新、ローカルモード)を実装済み。Tunnel は未実装。 / Cloudflare dynamic DNS for your own domain is implemented in open-easy-web local mode; Tunnel is not.

## 2026-12-29 開発はローカルPCが主 / The local PC is the main development machine
- 日本語: 開発はローカル PC(`F:\sandbox`)を主にする。使えないときは VPS・タブレット・スマホを使う分散処理にする(VPS は Rust をビルドしない)。使う端末はユーザーが変更できる。再開:「作業フォルダ f:\sandbox 再開して」。試作は `experiments/pyserver/dispatch.py`。
- English: develop on the local PC (`F:\sandbox`) first; when it is unavailable, distribute work to the VPS, tablets and phones (the VPS never builds Rust). The user can change the devices. Resume with "resume in f:\sandbox". Prototype: `experiments/pyserver/dispatch.py`.
