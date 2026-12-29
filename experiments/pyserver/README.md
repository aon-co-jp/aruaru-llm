# pyserver(FastAPI 試作・要約)

Rust版はそのまま稼働する。メールのワンタイムパスワード、CPU・メモリ・GPU・VRAM使用率、ローカルモデルでのコード生成。テスト4件成功。

```sh
pip install fastapi uvicorn httpx psutil
uvicorn app:app --host 127.0.0.1
```

- 環境変数: `ARUARU_ALLOWED_EMAILS` `SMTP_HOST` `SMTP_PORT` `SMTP_USER` `SMTP_PASSWORD` `SMTP_FROM` `ARUARU_MODEL_URL` `ARUARU_MODEL`
- `ARUARU_RUST_URL` を設定すると、Rust版の会話・生成・翻訳・分類・知識検索・OCRをログイン後 `/aruaru_llm.Llm/*` で中継(設定変更・テナント・導入・外部AIは中継しない。実接続は未試験)。
- 未実装: SMS、open-cpu監視(今は psutil+nvidia-smi)、RFold組込、リモート処理、各アプリ。
