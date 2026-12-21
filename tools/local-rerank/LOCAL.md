# 検索専用の常駐AI / Local reranking

    cargo build --release --locked --manifest-path tools/local-rerank/Cargo.toml

ARUARU_LLM_EMBED_MODEL_DIR に multilingual-e5-small のフォルダーを指定します。127.0.0.1:4600 の Connect Rerank だけを提供します。通常版と同時に同じポートでは起動しません。モデルは同梱しません。

Set ARUARU_LLM_EMBED_MODEL_DIR to the multilingual-e5-small directory. This worker serves only Connect Rerank on 127.0.0.1:4600. Keep that port free of other instances. Model files are separate.
