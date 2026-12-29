# DIGEST (2026-12-29) — これだけ読む。追記せず全体を書き直す / Read only this; rewrite, never append

- 目標(未達): Google/GitHub 調査+OSS の良い所どりで、Web・スマホアプリ・組み込み・ドライバー・OS を自動開発/DEBUG。Claude/Codex 無しで使える形を目指す。
- 動作先(目標): Linux サーバー、Windows/macOS/Linux/Android/iPhone/iPad。チャット+添付。
- 鍵: 指定ファイルだけ読む。表示・コミット・AI 送信しない。push/UP/配備/削除は了承後。
- 最初の課題(自動合否): お知らせ欄、動画一覧、検索・翻訳欄、壊れたページの修理。
- Web: 素人は HTML/CSS/一部 JS だけ。公開は Python 版、RMojo 版は完全一致後。

Goals (not yet met) and key-handling rules above; English details are in `CLAUDE.md`.

## aruaru-llm の運用 (2026-12-29 追記) / Running aruaru-llm
**日本語**: aruaru-llm は VPS で1つだけ動かし(非同期・マルチスレッド)、open-sec・pl2pl・各サイトで共用する(分身の術でメモリ節約)。公開ページ https://easy-web.tokyo/aruaru-llm で翻訳と検索を試せる。入口 `/aruaru-api/` は easy-web.tokyo だけにあり(aruaru.tokyo・audiocafe.tokyo はただのホームページなので置かない)、回数制限つき(全サイト合計)で翻訳と検索だけ。デスクトップ版は Windows と Linux(v0.2.7)。macOS 版、公開チャット、open-sec・pl2pl との自動接続は未実装。
**English**: One async, multi-threaded aruaru-llm instance on the VPS is shared by open-sec, pl2pl and the sites to save memory. Try translation and search at https://easy-web.tokyo/aruaru-llm. The `/aruaru-api/` entry exists only on easy-web.tokyo (aruaru.tokyo and audiocafe.tokyo are plain homepages and do not use it), rate limited (shared total), translation and search only. Desktop builds: Windows and Linux (v0.2.7). Not yet: macOS, public chat, automatic use from open-sec and pl2pl.
