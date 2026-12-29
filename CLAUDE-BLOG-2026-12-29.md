# aruaru-llm 開発日記(ダイジェスト)2026-12-29

ファイル名の決まり: `CLAUDE-BLOG-書いた日付`。必要最低限だけ書く。

## これは何か
Rust の共有 AI 応答 HTTP サービス(e5-small で意図分類、M2M100 で翻訳)。モデルは git に含めない。

## 決まり
- REST なし(Connect のみ)、版なし API。JSON は RJSON で安全に読む。
- 読むのは利用者が指定したファイルだけ。勝手に探し回らない。
- 中身を画面・ログ・コミットに出さず、AI の提供元にも送らない。
- push・アップロード・配備・削除は、送り先と内容を見せて、利用者の了承後に実行する(許可範囲を事前に決めた自動化は、その範囲内だけ)。

## 運用
- 本番は共有 VPS 1台(https://easy-web.tokyo/aruaru-llm)。VPS で Rust をビルドしない。`/root` から試験起動しない。

## 予定と未確認
- 開発は Linux が先、Windows / Android は後で移植。
- チャット画面と添付、各 OS アプリ、VPS・GitHub の自動化(設計のみ)。
- 未確認: Web デモのボタン、翻訳品質、古い `.v1` の統合。

## 再開
主な開発機は `F:\sandbox`。「作業フォルダ f:\sandbox 再開して」

## 公開先の方針(計画・未実施) / Hosting plan (not done)
- 日本語: 完成後は `alama.tokyo` で運用。再起動後は自動復帰。毎朝6時(JST)に新版を確認して自動更新(手元で作った配布版を検証して入替え、失敗時は戻す)。`easy-web.tokyo/aruaru-llm` は日英の紹介とダウンロードリンクにする。`alama.tokyo` はDNS未設定の可能性(クラウド側で名前解決できず)。
- English: run on `alama.tokyo` once complete, restart after reboots, check for a newer release at 06:00 JST daily and update itself (verified prebuilt release, roll back on failure). `easy-web.tokyo/aruaru-llm` becomes a JA/EN introduction with download links. `alama.tokyo` did not resolve from the cloud (DNS may be unset).
