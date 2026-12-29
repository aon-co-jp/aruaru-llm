# aruaru-llm Python 試作 / Python prototype

**日本語**: FastAPI の試作。Rust 版はそのまま稼働。メールのワンタイムパスワード、CPU・メモリ・GPU・VRAM 使用率、PC のローカルモデルでのコード生成。テスト4件成功。起動: `pip install fastapi uvicorn httpx psutil` の後 `uvicorn app:app --host 127.0.0.1`。環境変数: `ARUARU_ALLOWED_EMAILS`、`SMTP_HOST` `SMTP_PORT` `SMTP_USER` `SMTP_PASSWORD` `SMTP_FROM`、`ARUARU_MODEL_URL` `ARUARU_MODEL`。未実装: SMS、open-cpu 経由の監視(今は psutil と nvidia-smi)、RFold の組み込み、リモート処理、各アプリ。実メール送信と実モデルは未試験。

**English**: A FastAPI prototype; the Rust version keeps running. Email one-time password, CPU/memory/GPU/VRAM usage, code writing by a local model on the PC. 4 tests pass. Run with `uvicorn app:app --host 127.0.0.1`. Not yet: SMS, monitoring through open-cpu (psutil and nvidia-smi for now), RFold, remote processing, the apps. Real mail and a real model are untested.
