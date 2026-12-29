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

## スマホ計測と作業プログラム (2026-12-30) / Phone results and worker
- 日本語: Android(A78×4+A55×4、メモリー11.2GiB)で open-cpu を実測。NEON の RAID 用計算は1コアで約4.8倍、4コアが最速(23,686 MiB/s、内積33.4 GFLOP/s)で7コアは低下。スマホに任せる仕事は4本まで。処理の優先順は PC、スマホ、クラウド(重い仕事はスマホに回さない)。作業プログラムは aruaru-llm の `experiments/pyserver/worker.py`(軽い仕事のみ、https サーバー未公開)。
- English: open-cpu measured on an Android phone (4x A78 + 4x A55, 11.2 GiB). NEON GF math is about 4.8x faster on one core; 4 threads were fastest (23,686 MiB/s, dot 33.4 GFLOP/s), 7 were slower, so use at most 4 on the phone. Priority: PC, phone, cloud (no heavy jobs on phones). Worker: aruaru-llm `experiments/pyserver/worker.py` (light jobs only; no https server published yet).

## 公開ドメインの変更 (2026-12-30) / Domain change
- 日本語: aruaru-llm の運用ドメインは alama.tokyo ではなく **aruaru.info** にする(上の alama.tokyo の記述は読み替える)。DNS の反映は未確認、配備は未実施。
- English: aruaru-llm will run at **aruaru.info**, not alama.tokyo (read earlier alama.tokyo notes that way). DNS not yet visible; not deployed.

## runo.tokyo へ配備 (2026-12-30) / Deployed at runo.tokyo
- 日本語: 公開先は aruaru.info ではなく **https://runo.tokyo/**。Python 版を配備済み。前のトップは `/home`、他の経路は従来どおり。SMTP 未設定のためログイン不可。VPS の再起動試験は未実施。戻すには `/root/open-web-server/domains.toml.bak-20261230-014341` を復元して open-web-server を再起動。
- English: published at **https://runo.tokyo/** (not aruaru.info). The old top page is at `/home`; other paths are unchanged. Login is unavailable until SMTP is set; reboot not tested. Revert by restoring that domains.toml backup and restarting open-web-server.
