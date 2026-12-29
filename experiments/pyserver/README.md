# aruaru-llm Python 試作 / Python prototype

**日本語**: FastAPI の試作。Rust 版はそのまま稼働。メールのワンタイムパスワード、CPU・メモリ・GPU・VRAM 使用率、PC のローカルモデルでのコード生成。テスト4件成功。起動: `pip install fastapi uvicorn httpx psutil` の後 `uvicorn app:app --host 127.0.0.1`。環境変数: `ARUARU_ALLOWED_EMAILS`、`SMTP_HOST` `SMTP_PORT` `SMTP_USER` `SMTP_PASSWORD` `SMTP_FROM`、`ARUARU_MODEL_URL` `ARUARU_MODEL`。未実装: SMS、open-cpu 経由の監視(今は psutil と nvidia-smi)、RFold の組み込み、リモート処理、各アプリ。実メール送信と実モデルは未試験。

**English**: A FastAPI prototype; the Rust version keeps running. Email one-time password, CPU/memory/GPU/VRAM usage, code writing by a local model on the PC. 4 tests pass. Run with `uvicorn app:app --host 127.0.0.1`. Not yet: SMS, monitoring through open-cpu (psutil and nvidia-smi for now), RFold, remote processing, the apps. Real mail and a real model are untested.

## 分散処理 / Distributed jobs
**日本語**: PC が主。使えないときは VPS→タブレット→スマホの順。順番と使う端末は `/aruaru.Work/SetDevices` で変更。VPS は Rust をビルドしない。端末は `ARUARU_WORKER_TOKEN`(32文字以上、HTTPS で使う)で仕事を取りに来る。未実装: 各端末で実際に仕事をする worker プログラム、画面、再起動後の保存。
**English**: The PC comes first; otherwise VPS, then tablet, then phone. Change the order or the devices with `/aruaru.Work/SetDevices`. The VPS never builds Rust. Devices pull jobs with `ARUARU_WORKER_TOKEN` (32+ characters, use HTTPS). Not yet: the worker program that does the work on each device, the screen, persistence across restarts.

## Rust 版との融合 / Merged with the Rust version
**日本語**: `ARUARU_RUST_URL`(この PC の Rust 版)を設定すると、会話・生成・翻訳・分類・知識検索・OCR などを `/aruaru_llm.Llm/*` でログイン後に使える。設定変更・テナント・導入・外部 AI は中継しない。今後1機能ずつ Python へ書き直す。実際の Rust 版との接続は未試験。
**English**: With `ARUARU_RUST_URL` (the Rust version on this computer), chat, generation, translation, classification, knowledge search, OCR and more are available after login under `/aruaru_llm.Llm/*`. Settings, tenants, installs and external AI providers are not passed through. Functions will be rewritten in Python one by one. Not yet tested against a running Rust version.
