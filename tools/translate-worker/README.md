# translate-worker(要約)

翻訳を別プロセスで行う(本体側は `POST /v1/translate`)。M2M100 418M(MITと思われる。採用前にモデルカードを確認)+CTranslate2(MIT)。置き換えの理由は `src/nllb.rs` の冒頭。

準備(変換だけ Python):

```sh
pip install ctranslate2 sentencepiece transformers torch huggingface_hub
ct2-transformers-converter --model facebook/m2m100_418M --output_dir m2m100_ct2 --quantization int8
python -c "from huggingface_hub import hf_hub_download as d; import shutil; shutil.copy(d('facebook/m2m100_418M','sentencepiece.bpe.model'),'m2m100_ct2/')"
```

起動:

```sh
cd tools/translate-worker && cargo build --release
ARUARU_TRANSLATE_MODEL_DIR=./m2m100_ct2 ./target/release/translate-worker  # 127.0.0.1:4620
ARUARU_TRANSLATE_URL=http://127.0.0.1:4620 aruaru-llm ...
```

Connect: `POST /aruaru_translate.v1.Translate/Translate`(JSON)、127.0.0.1 のみ。
