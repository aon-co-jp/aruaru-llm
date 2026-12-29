# local-rerank(要約)

```sh
cargo build --release --locked --manifest-path tools/local-rerank/Cargo.toml
```

- `ARUARU_LLM_EMBED_MODEL_DIR` に multilingual-e5-small のフォルダを指定(モデルは非同梱)。
- Connect の Rerank のみ、127.0.0.1:4600。通常版と同じポートなので同時に起動しない。
