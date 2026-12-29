# PORTING.md — aruaru-llm を他プロジェクトへお引越しする際のガイド

> 🎯 **移植時の前提(2026-08-29)**: aruaru-dbはRPoemとのSETで初めて
> 「REST API不要・Cosmo有料版互換」の価値が成立する(正本:
> aruaru-db/CLAUDE.md冒頭)。aruaru-llmはopen-cudaとのSETで独立した
> AI推論層のため、この方針の直接の対象外だが、`src/tenants.rs`拡張時は
> 念頭に置くこと。

> **2026-07-25 更新**: 開発方針ファイル(`CLAUDE.md`)の見出しを
> 「設計思想＆開発方針＆開発環境ルール」へ改名しました
> (設計思想・開発方針・開発環境ルールを明確に区別)。移設先でも
> `CLAUDE.md`の内容を必ず確認してください。


## -1. Model Folding(2026-09-01新設)——依存先`open-cuda`側`open-cuda-llm`クレートの新規API

`POST /v1/models/fold-layers`(3モード: 独立閾値/連続ブロック探索/線形
アダプタ)・`POST /v1/models/layer-redundancy`の実体は`open-cuda`側
`open-cuda-llm::GptModel`の`analyze_layer_redundancy`/
`prune_redundant_layers`/`find_best_layer_block_to_remove`/
`remove_layer_block`/`fold_block_with_linear_adapter`にある
(このリポジトリは薄いHTTPラッパー`generation.rs`のみ)。移植先でも
`open-cuda`をsibling path依存として持ってくる際は、この一式が
`crates/open-cuda-llm/src/lib.rs`に含まれることを確認すること。
「DeepSeekの折りたたみ理論」は実在しない技術である旨・実装した
代替手法(ShortGPT/Gromov et al./SHIFT-LLM/SlimLLM着想)の詳細は
`CLAUDE.md`のHANDOFF(2026-09-01)を必ず読むこと——移植先で同じ質問
(「DeepSeekの折りたたみを実装して」)を受けた場合、同じ調査を
繰り返す前にまずこの記録を参照すること。

## 0. Google検索APIキーのリクエスト単位オーバーライド(2026-08-25新設)

`POST /v1/generate-with-search`は任意フィールド`google_search_api_key`/
`google_search_cx`を受け付ける。両方指定された場合、プロセス全体で
共有されるグローバル設定(環境変数/`POST /v1/settings/google-search`)には
一切触れず、そのリクエスト限りの認証情報として`web_search::
search_with_credentials()`を使う。**複数の訪問者が同一インスタンスを
共有するデプロイ(VPS等)では、この経路を使うことで訪問者間のAPIキー・
クォータの意図しない共有・消費を防げる**——移植先でも同様のマルチ
テナント公開シナリオがあれば、この設計をそのまま踏襲すること。

## 0b. ブラウザ内AI実行(WASM+WebGPU)構想(2026-08-25追記、計画段階)

RPoemの`PORTING.md`/`CLAUDE.md`(2026-08-25エントリ)に技術検証結果
(`wgpu`のwasm32ビルド成功)・段階的導入計画を記載済み。第1段階では
このリポジトリのGPT-2/distilgpt2生成ロジック(現状CPU実行)を
`wasm32-unknown-unknown`向けにビルドできるCargo featureを追加する
想定——移植先でこの機能を先行実装する場合はRPoem側のCLAUDE.mdを
必ず先に確認すること。

## 1. open-cuda連携パターン(SET構成)

`src/scoring.rs`に、open-cudaの`GpuDevice`実行パイプライン
(`alloc_buffer`→`copy_from_host`→`launch_kernel`→`synchronize`→
`copy_to_host`)を実際に呼び出すパターンをまとめている。

移植手順:
1. `Cargo.toml`に、移植先から見た相対パスで`opencuda-core`/
   `opencuda-cpu`をpath依存として追加する(本リポジトリとopen-cudaが
   同じ親ディレクトリ配下にある前提。`../open-cuda/crates/...`)。
2. `src/scoring.rs`の`elementwise_multiply_via_opencuda`関数
   (open-cudaの`examples/vector_add`と同一の安全性根拠を持つ最小
   カーネル実行パターン)をそのままコピーし、用途に応じてカーネルの
   演算内容(乗算→加算等)を書き換える。
3. 依存先(open-cuda)のデフォルトfeatureは`winfsp_backend`/`gpu_accel`
   だが、`opencuda-core`/`opencuda-cpu`単体はこれらのfeatureに依存
   しないため、追加のSDK(WinFsp/dxc等)は不要。

## 2. ルールベース意図分類(将来の実LLM差し替え前提の設計)

`INTENTS`定数(キーワード・応答文の組)と、`best_intent()`関数の
シグネチャ(`&str` → `Option<&Intent>`)を維持したまま、内部実装だけを
実際のLLM呼び出しに差し替えられるようにしてある。`engine`フィールドに
常に実装方式を正直に返すことで、呼び出し側が「本物のAIかどうか」を
判別できるようにする設計は、他プロジェクトへ移植する際にも踏襲すること。

## 3. HTTP API層

**2026-07-31更新**: `main.rs`は本家`poem`クレートではなく`RPoem`
(`open-runo-poem-compat`、path依存)を使用する。`Data<T>`抽出子が無いため、
共有状態(`Arc<dyn GpuDevice>`・`Arc<TenantRegistry>`)はハンドラ登録時の
クロージャで`Arc::clone`をキャプチャするパターンに置き換わっている
(デバイスをリクエストごとに再生成しない、という設計意図自体は不変)。
他プロジェクトへ移植する際は、`open-runo-poem-compat`の
`Route::new().at(path, get(handler_fn(...)))`+`handler_fn`+
`Json::from_body(req).await`+`PathParams::from(params)`という組み合わせを
テンプレートとして使えばよい(本リポジトリの`src/main.rs`がそのまま
参考実装になる)。

## 3.5. 空入力の入力検証パターン(2026-08-06追加)

`POST /v1/generate`/`POST /v1/translate`が空の`prompt`/`text`を受け
取った場合、以前はトークナイザ内部の「0トークン」エラーが本物のバック
エンド障害と区別できず、誤解を招く`503 Service Unavailable`を返して
いた実バグがあった。`main.rs`のハンドラ冒頭で明示的な入力検証
(`prompt must not be empty`等、`400 Bad Request`)を追加して解消。
他プロジェクトのAPIハンドラでも、「内部コンポーネントのエラーを
そのまま外部エラーコードへ透過させていないか」(特に空入力・境界値)を
確認する価値がある——本件と同型のバグが`/v1/chat`・
`/v1/classify-security`にも潜んでいないかは未監査(次回課題)。

## 4. 「分身の術」テナント登録パターン(`open-web-server`と共通)

`src/tenants.rs`の`TenantRegistry`(`RwLock<HashMap<String, TenantInfo>>`)
+ `main.rs`の`POST /admin/tenants`・`GET /admin/tenants`・
`DELETE /admin/tenants/:host`(`x-admin-token`ヘッダ簡易認証)は、
「1インスタンスを複数ドメインが共有し、ドメインごとの個別インストールを
不要にする」という`open-web-server`/`open-easy-web`と同じ設計思想の
最小実装。他プロジェクトへ移植する際は、この3ファイル
(`tenants.rs`本体、`main.rs`の管理ハンドラ、`check_admin_token`)を
そのままコピーし、`TenantInfo`のフィールドだけ用途に応じて拡張すること。

## 5. 本格的な生成能力(`opencuda-llm::GptModel`、2026-07-25追加)

`src/generation.rs`に、GPT-2 124M実重み(`openai-community/gpt2`)を
`OnceLock`でプロセス内キャッシュしつつロード・貪欲デコードするパターンを
まとめている(`opencuda-bert::BertModel::load`と同じ設計思想)。

移植手順:
1. `Cargo.toml`に`opencuda-llm = { path = "../open-cuda/crates/opencuda-llm" }`
   をpath依存として追加する(本リポジトリとopen-cudaが同じ親ディレクトリ
   配下にある前提、他の`opencuda-*`依存と同じsibling pathパターン)。
2. `src/generation.rs`をそのままコピーする。`model_dir()`のデフォルトパス
   (`../open-cuda/crates/opencuda-llm/models/gpt2`)と環境変数名
   (`ARUARU_LLM_GPT2_DIR`)は移植先の事情に合わせて変更してよい。
3. `main.rs`に`POST /v1/generate`ハンドラを追加する(`GenerateRequest`/
   `GenerateResponse`/`GenerateErrorResponse`ごとコピー可能)。
4. **重要(誇大表示の回避)**: `disclosure`フィールド(GPT-2 124Mが小型・
   2019年モデルであり最新商用LLMと同等でないことを明記)は、レスポンス
   から省略しないこと。`engine`フィールドに実装方式
   (`gpt2-124m-greedy-decode-v0-opencuda-llm-cpu`)を常に正直に返す設計も
   踏襲すること。
5. **意図分類(`/v1/chat`)と生成(`/v1/generate`)を無理に統合しない**
   ——役割が異なる(前者は軽量・高速な定型応答振り分け、後者は本格的だが
   重い自由文生成)ため、別エンドポイントとして両方提供するのがこの
   エコシステムの設計方針。

## 6. ハードウェア検出→推奨LLMサイズ→自動ダウンロード(2026-07-27追加)

`src/hardware.rs`(VRAM容量→推奨モデルサイズの簡易ヒューリスティック、
`open-cuda`/`open-directx`のGPU検出結果をどちらの経路から取るか)と、
`main.rs`の`GET /v1/recommend`・`POST /v1/recommend-and-download`・
`GET /`(`static/index.html`の最小UI)を新設した。

移植手順:
1. `Cargo.toml`に`opencuda-vulkan`/`opencuda-directx`をoptional
   path依存として追加し、`hw-detect-vulkan`/`hw-detect-directx`
   feature(既定無効)を定義する(`hw-detect-vulkan = ["dep:opencuda-vulkan",
   "opencuda-vulkan/real-vulkan"]`のように、上流クレート自身のopt-in
   feature〈`real-vulkan`/`real-dx12`〉へ連鎖させる)。**重要**: これらの
   featureを既定で有効にしないこと——Android等クロスコンパイル環境や
   CI環境でVulkanローダー/Windows SDKへの依存を強制しないため
   (`opencuda-vulkan`/`opencuda-directx`自身の既存の設計方針と同じ)。
2. `src/hardware.rs`をそのままコピーする。VRAM閾値
   (`recommend_id_for_vram`)は`model_catalog::CATALOG`のサイズ構成に
   合わせて調整すること。
3. Vulkan/DirectXを両方有効にした場合、片方を優先しもう片方はクロス
   チェック(`cross_check_agreement`フィールド)として扱う設計を維持
   すること——「どちらの経路の情報を実際に使っているか」を常に
   レスポンスへ明記する(誇大表示回避、`detection_path`フィールド)。
4. `main.rs`に`GET /v1/recommend`(検出のみ)・
   `POST /v1/recommend-and-download`(検出→ダウンロード→ホットスワップ
   切り替えまで一括)ハンドラを追加する。切り替え失敗時は現在動作中の
   モデルを維持すること(`generation::select_model`と同じ「失敗しても
   サービスを壊さない」設計を踏襲)。
5. **正直な開示を省略しないこと**: VRAM容量とモデルサイズの単純比較に
   過ぎず精密な性能予測ではない旨(`hardware.rs`モジュールdoc参照)を、
   レスポンスの`disclosure_ja`フィールドとUI双方に必ず表示すること。
6. UIを追加する場合、Tauri/Node.js/TypeScript等の重量フレームワークを
   導入せず、`static/index.html`(`include_str!`でRustバイナリへ埋め込み、
   `poem`から`text/html`で配信)のような最小構成に留めること
   (過剰実装を避ける、このエコシステム共通の設計方針)。

## 7. 翻訳プラグイン(`nllb-translate` feature、2026-08-04追加)

`POST /v1/translate`のGPT-2流用実装は実用に耐えないと実HTTP検証で判明
したため、`rust-bert`(M2M100)によるオープンソース専用翻訳モデルを
Cargo featureの着脱式プラグインとして追加した(`src/nllb.rs`)。

移植手順:
1. `Cargo.toml`に`rust-bert = { version = "0.23", optional = true }`・
   `tch = { version = "0.17", optional = true }`を追加し、
   `[features]`に`nllb-translate = ["dep:rust-bert", "dep:tch"]`
   (既定オフ)を追加する。
2. `src/nllb.rs`をそのままコピーする(`#[cfg(feature = "nllb-translate")]`
   で完全に分岐しており、移植先のCargo.tomlに同名featureを用意すれば
   無変更で動く設計)。
3. 翻訳エンドポイントのハンドラで、まず`nllb::translate_with_nllb(...)`
   を試み、`Err`の場合のみ既存の生成実装(GPT-2等)へフォールバックする
   構成にする。
4. **正直な開示・移植時の注意**: `rust-bert`は`tch`(libtorch、
   PyTorchのC++ライブラリ)への依存が必須で、このエコシステムの他の
   モデル(GPT-2・BERT・Whisper相当)が貫く「手作りRust実装+
   safetensors直接ロード」方針から意図的に外れる大きな依存。移植先が
   このビルド時間・依存グラフの増加を許容できるか、着手前に判断
   すること。`nllb-translate` feature未指定であれば依存は一切ビルドに
   含まれないため、既定では影響ゼロ。

## 8. 実推論のVulkanディスパッチ(`real-vulkan` feature、2026-08-04追加、未完成につき移植非推奨)

`main()`のデバイス選択を`opencuda_vulkan::real::VulkanDevice`へ
切り替えるオプトインfeature。移植手順自体は`hw-detect-vulkan`と同型
(`Cargo.toml`に`opencuda-vulkan`をoptional path依存として追加、
`real-vulkan = ["dep:opencuda-vulkan", "opencuda-vulkan/real-vulkan"]`、
`main()`を`#[cfg(feature = "real-vulkan")]`で分岐、構築失敗時はCPUへ
フォールバック)だが、**現時点では実際のGEMMディスパッチが機能しない
既知バグが`open-cuda`側`open-cuda-llm`クレートにある**(`Linear::forward`
が`matmul.spv`を`sgemm`へ渡していないため`GemmPath::VulkanGeneric`選択時に
即座にエラー、詳細はREADME.md「実推論ディスパッチ先としてのVulkan」節・
`CLAUDE.md`HANDOFF参照)。**このfeatureパターン自体を他プロジェクトへ
移植するのは、`open-cuda`側の修正が完了し実機で速度改善が確認できてから
にすること**(現状は「配線したが動かない」状態を複製するだけになる)。

## 繰り返しペナルティ(2026-08-10新設、`open-cuda`側`GptModel::
generate_with_repetition_penalty`)

`src/generation.rs::generate`は、対話ファインチューニング無しの素の
GPT-2貪欲デコードが陥る既知の劣化モード(同一文字列の無限ループ)への
根本対応として、`open-cuda`側の`GptModel::generate_with_repetition_
penalty`(CTRL方式、penalty>1.0で既に登場したトークンのlogitを弱める)を
既定`1.3`で呼ぶ。移植手順:

1. `open-cuda`側`crates/open-cuda-llm`が`generate_with_repetition_
   penalty`(および後方互換ラッパー`generate`)を持つことを確認する
   (2026-08-10以降のコミットに存在)。
2. `src/generation.rs::default_repetition_penalty()`
   (`ARUARU_LLM_REPETITION_PENALTY`環境変数、既定`1.3`)と、`generate()`
   内の呼び出し(`model.generate_with_repetition_penalty(device,
   &prompt_ids, max_new_tokens, default_repetition_penalty())`)を
   そのままコピーする。
3. `penalty=1.0`にすると既存の`generate()`(ペナルティ無し)と完全に
   同一の出力になる(`open-cuda`側テスト
   `repetition_penalty_reduces_degenerate_loop_on_real_gpt2_weights`の
   `via_generate == no_penalty`アサーションで裏付け済み)ため、移植先で
   挙動を変えたくない場合はこの値に設定すればよい。

## 9. 音声認識(`POST /v1/transcribe`、whisper.cpp CLI、2026-08-29追加)

`POST /v1/transcribe`(`src/transcribe.rs`)を他プロジェクトへ持ち込む
場合の要点。正本は `open-english/docs/SPEECH_RECOGNITION_REDESIGN.md`
§P2-β。

1. **`whisper-rs` を直接リンクしないこと**(最重要)。`whisper-rs-sys` は
   Windows(MSVC)で bindgen が glibc 固有型を生成して破綻する既知
   ブロッカーがあり、`0.16.0` でも `WHISPER_DONT_GENERATE_BINDINGS=1`
   でも解消しない(issue 2026-04-21、公式 fix 未提供)。代わりに
   **whisper.cpp の公式リリース同梱プレビルド CLI(`whisper-cli` / 旧
   `main`)を子プロセス起動**する(`Db::backup_postgres_via_pg_dump` が
   `pg_dump` を、`component_update` が `Expand-Archive` を、Android 連携が
   `adb` を子プロセスで呼ぶのと同じパターン)。C++ リンク・bindgen を
   完全回避できるため **Cargo feature は不要**——`src/transcribe.rs` は
   常にコンパイルされ、`is_available()` = `cli_present() && model_present()`
   の**実行時**判定で可否を出す。
2. 実装(`src/transcribe.rs`、~250 行、外部 crate 追加なし): 16kHz mono
   f32 PCM → 最小 WAV を手書き(44 バイトヘッダ + i16 サンプル)→
   `whisper-cli -m <model> -f <wav> -l <lang|auto> -oj -of <prefix> -nt
   -np -t <n>` を `std::process::Command` で起動 → `<prefix>.json` を
   `serde_json::Value` で緩くパース(`transcription[].text` 連結、
   `result.language`)。壁時計上限(既定 300s、`*_TIMEOUT_SECS`)超過で
   `child.kill()`。スクラッチは `std::env::temp_dir()` 下の一意サブ
   ディレクトリ(`tempfile` crate を実行時依存に加えない)。
3. パス解決: `ARUARU_LLM_WHISPER_CLI`(既定 `<crate>/models/whisper/
   whisper-cli[.exe]`、`main[.exe]` もフォールバック)、
   `ARUARU_LLM_WHISPER_MODEL`(既定 `.../ggml-base.bin`)。どちらも
   リポジトリ非同梱。無ければ `503` + 入手先(whisper.cpp releases)を案内。
4. 入力は **16kHz mono f32 PCM の LE バイト列を base64 化**したもの
   (呼び出し側=ブラウザが `OfflineAudioContext` で 16kHz へリサンプル
   済みの `Float32Array` をそのまま送る想定)。`sample_rate ≠ 16000` /
   base64 不正 / 4 の倍数でない / 10 分超(~38MB)はいずれも `400`。
5. 重い子プロセス処理は `tokio::task::spawn_blocking` へ逃がす
   (`generate` ハンドラと同じ)。
6. `GET /v1/runtime` に `whisper` 段(`available` / `backend` /
   `cli_path` / `cli_present` / `model_path` / `model_present` /
   `detail`)を追加し、CLI とモデルの実在を**正直に**見せる。両方
   true のときだけ実際に書き起こせる。

## 注意事項

- 本プロジェクトは「LLM」を名乗り、2026-07-25以降`/v1/generate`で実際の
  GPT-2 124M自己回帰生成が可能になったが、GPT-2 124M自体は小型・2019年
  モデルであり最新商用LLM(GPT-4等)と同等の性能ではない旨を、移植先でも
  必ず明記すること(誇大表示の回避、このエコシステム共通の「正直な開示」
  規約)。`/v1/chat`(意図分類)は引き続きルールベース+エンコーダの
  意味的類似度分類であり、こちらもニューラル対話生成そのものではない
  ことを混同しないこと。

## 追記(2026-09-21): アクセラレーター検出APIの移植ポイント / Accelerator detection API porting notes

**日本語**: `/v1/accelerators`は`hardware::detect_accelerators()`(Windows: PowerShellのCIMでNPU名、adbでUSB接続Android)+論理コア数。Linux/VPSではNPU検出は未実装(`None`)。CPU命令は`open_cpu::inventory()`(パス依存`../open-cpu`)。

**English**: `/v1/accelerators` wraps `hardware::detect_accelerators()` (Windows: NPU name via PowerShell/CIM, USB Android via adb) plus the logical core count. NPU detection is not implemented on Linux/VPS (`None`). CPU features come from `open_cpu::inventory()` (path dependency `../open-cpu`).

## HANDOFF追記(2026-09-22、本日後半のまとめ・多言語) / HANDOFF addendum (2026-09-22, later today, multilingual)

**日本語**: 本日追加した機能: (1) 管理者専用のAI優先順位番号付け(#1-3)、(2) 四つの9パズルの自動採点(演算子・括弧の全角半角/日本語表記ゆれを正規化、括弧忘れのみ半分正解、÷9丸ごと忘れは不正解)、
(3) 自分のAPIキー設定時はWEB版共有AIと併用しない(自分の鍵を優先・排他利用)、(4) タイ語・ベトナム語・フィリピン語・ミャンマー語・クルド語・トルコ語・ロマンシュ語を学習言語に追加(文化・敬語の豆知識つき)、
(5) 学びたい言語・応答言語・レベルの保存(PC/スマホ/タブレット共通)、(6) 話題ガイドにGoogle画像検索リンク追加、(7) 文字入力/音声入力/翻訳/AI自身の知識に自信が無い時のGoogle検索自動裏取り(3つの理由を利用者へ開示)、
(8) 3〜4ヶ国語同時ハイブリッド表示(hybrid3/hybrid4)、(9) 「今日のニュースは?」が公開WEB版で常に失敗していた不具合修正(`/v1/public/news/for?country=...`、質問言語で国を判定)、
(10) ニュースダイジェストの国別DATABASE化(TTL3時間、`data/news_by_country.json`)+日付記録(検索日時・記事取得日時、`retrieved_at_unix`)、(11) 8日以上前のニュースを生きているDBから追い出しMarkdownへアーカイブする仕組み
(`prune_and_archive_stale_news`、GitHubへの実際のpushは今回未実装——常時稼働プロセスへ書き込み資格情報を持たせないための意図的な判断、実際のpushは今後Claude Code経由で手動実施)、
(12) 「もっと簡単に」「難しい」発言でレベルを自動的に1段下げる機能+ネイティブ表現アドバイスの指示、(13) 「最新の情報が欲しい」ニュアンス検出でGoogle検索・GitHub調査を自動的に有効化。
**未着手**: 実際のGitHubアーカイブpush、GitHub Actionsやスケジュールタスクとしての定期実行の自動化(`news_prune_archive`エンドポイントは実装済みだが、呼び出しの自動化・cron化は未着手)。

**English**: Features added today: (1) admin-only AI priority numbering (#1-3), (2) automatic grading for the four-nines puzzle, (3) own API key now excludes the shared web AI (exclusive use), (4) added Thai/Vietnamese/Filipino/Burmese/Kurdish/Turkish/Romansh as learn languages (with cultural tips),
(5) persisted learn-target/reply-lang/level across PC/phone/tablet, (6) Google Images links in topic guides, (7) automatic Google-search grounding when text/voice/translation/AI-knowledge confidence is low (with a visible reason), (8) 3/4-language simultaneous hybrid mode,
(9) fixed "today's news" always failing on the public web version, now picks the country from the question's language, (10) per-country news digest database (3h TTL) with retrieval timestamps on each item, (11) archiving of news older than 8 days out of the live DB into a local Markdown file
(actual GitHub push not yet automated — deliberately not giving the always-running server process write credentials; the real push will be done manually via Claude Code), (12) auto level step-down on "too difficult/simpler please", (13) auto-enabling Google/GitHub search on "latest info" phrasing.
**Not done yet**: actually pushing the archive to GitHub, and scheduling/cron automation for `news_prune_archive`.

## HANDOFF追記(2026-09-22、多言語版) / Multilingual handoff addendum

**简体中文**: 今天新增的功能:(1)管理员专用的AI优先级编号(#1-3),(2)"四个9"数学谜题自动评分(标准化全角/半角运算符及日语表达,只忘记括号记为半对,完全忘记÷9记为错误),
(3)设置自己的API密钥后不再与网页版共享AI并用(优先且排他使用自己的密钥),(4)新增泰语、越南语、菲律宾语、缅甸语、库尔德语、土耳其语、罗曼什语作为学习语言(附文化及敬语小知识),
(5)学习语言/回复语言/等级设置可跨PC、手机、平板保存,(6)话题指南中新增Google图片搜索链接,(7)当文字输入/语音输入/翻译/AI自身知识置信度低时自动通过Google搜索核实(并向用户说明三种触发原因),
(8)支持3~4种语言同时混合显示(hybrid3/hybrid4),(9)修复了公开网页版"今天的新闻"功能一直失败的问题(新增`/v1/public/news/for?country=...`,根据提问语言判断国家),
(10)按国家分类的新闻摘要数据库(TTL 3小时,`data/news_by_country.json`)并记录检索/发布日期(`retrieved_at_unix`),(11)将8天以上的旧新闻从活跃数据库中清除并归档为Markdown文件
(实际推送到GitHub的部分本次尚未实现——刻意不给常驻运行的服务器进程赋予GitHub写入权限,实际推送将来通过Claude Code手动完成),
(12)当用户说"简单一点"或"太难了"时自动降低一级难度,并附带母语者表达建议,(13)检测到"想要最新信息"的语气时自动启用Google搜索与GitHub调查。
**尚未完成**: 实际推送新闻归档到GitHub、以及`news_prune_archive`的定时/自动化执行。

**繁體中文**: 今天新增的功能:(1)管理員專用的AI優先順序編號(#1-3),(2)「四個9」數學謎題自動評分(標準化全形/半形運算子及日語表達,只忘記括號記為半對,完全忘記÷9記為錯誤),
(3)設定自己的API金鑰後不再與網頁版共用AI並用(優先且排他使用自己的金鑰),(4)新增泰語、越南語、菲律賓語、緬甸語、庫德語、土耳其語、羅曼什語作為學習語言(附文化及敬語小知識),
(5)學習語言/回覆語言/等級設定可跨PC、手機、平板保存,(6)話題指南中新增Google圖片搜尋連結,(7)當文字輸入/語音輸入/翻譯/AI自身知識信心度低時自動透過Google搜尋核實(並向使用者說明三種觸發原因),
(8)支援3~4種語言同時混合顯示(hybrid3/hybrid4),(9)修復了公開網頁版「今天的新聞」功能一直失敗的問題(新增`/v1/public/news/for?country=...`,依提問語言判斷國家),
(10)依國家分類的新聞摘要資料庫(TTL 3小時,`data/news_by_country.json`)並記錄檢索/發布日期(`retrieved_at_unix`),(11)將8天以上的舊新聞從活躍資料庫中清除並歸檔為Markdown檔案
(實際推送到GitHub的部分本次尚未實作——刻意不給常駐運行的伺服器行程賦予GitHub寫入權限,實際推送將來透過Claude Code手動完成),
(12)當使用者說「簡單一點」或「太難了」時自動降低一級難度,並附帶母語者表達建議,(13)偵測到「想要最新資訊」的語氣時自動啟用Google搜尋與GitHub調查。
**尚未完成**: 實際推送新聞歸檔到GitHub、以及`news_prune_archive`的排程/自動化執行。

**Français**: Fonctionnalités ajoutées aujourd'hui : (1) numérotation de priorité IA réservée aux admins (#1-3), (2) notation automatique du puzzle des « quatre 9 » (normalisation des opérateurs pleine/demi-chasse et des expressions japonaises ; oubli des parenthèses seul = à moitié correct, oubli complet de ÷9 = incorrect),
(3) l'utilisation de sa propre clé API exclut désormais l'IA partagée du site web (usage exclusif de sa propre clé), (4) ajout du thaï, vietnamien, philippin, birman, kurde, turc et romanche comme langues d'apprentissage (avec notes culturelles),
(5) persistance des préférences (langue cible, langue de réponse, niveau) sur PC/mobile/tablette, (6) liens de recherche d'images Google dans les guides thématiques, (7) recherche Google automatique lorsque la confiance dans la saisie texte/vocale/traduction/connaissance de l'IA est faible (raison affichée à l'utilisateur),
(8) mode hybride 3/4 langues simultané (hybrid3/hybrid4), (9) correction du bug où « les nouvelles du jour » échouaient toujours sur le site public (nouvelle route `/v1/public/news/for?country=...`, pays déterminé par la langue de la question),
(10) base de données d'actualités par pays (TTL 3h, `data/news_by_country.json`) avec horodatage de récupération (`retrieved_at_unix`), (11) archivage des actualités de plus de 8 jours vers un fichier Markdown local
(le push GitHub réel n'est pas encore automatisé — décision délibérée de ne pas donner d'identifiants d'écriture GitHub au processus serveur permanent ; le push sera fait manuellement via Claude Code), (12) rétrogradation automatique du niveau sur demande explicite (« plus simple », « trop difficile ») avec conseils de formulation naturelle,
(13) activation automatique de la recherche Google/GitHub sur détection d'une intention « informations les plus récentes ».
**Non terminé** : push réel de l'archive vers GitHub, automatisation planifiée de `news_prune_archive`.

**Deutsch**: Heute hinzugefügte Funktionen: (1) nur für Admins sichtbare KI-Prioritätsnummerierung (#1-3), (2) automatische Bewertung des „Vier-Neunen"-Rätsels (Normalisierung von Voll-/Halbbreiten-Operatoren und japanischen Ausdrücken; nur vergessene Klammern = halb richtig, komplett vergessenes ÷9 = falsch),
(3) eigener API-Schlüssel schließt die gemeinsame Web-KI nun aus (exklusive Nutzung des eigenen Schlüssels), (4) Thailändisch, Vietnamesisch, Filipino, Birmanisch, Kurdisch, Türkisch und Rätoromanisch als Lernsprachen hinzugefügt (mit kulturellen Hinweisen),
(5) Speicherung von Zielsprache/Antwortsprache/Niveau geräteübergreifend (PC/Handy/Tablet), (6) Google-Bildersuche-Links in Themenführern, (7) automatische Google-Suchabsicherung bei geringer Konfidenz bei Text-/Spracheingabe/Übersetzung/KI-Wissen (Grund wird dem Nutzer angezeigt),
(8) gleichzeitiger 3/4-Sprachen-Hybridmodus (hybrid3/hybrid4), (9) Fehlerbehebung: „heutige Nachrichten" funktionierten auf der öffentlichen Website nie (neue Route `/v1/public/news/for?country=...`, Land wird anhand der Fragesprache bestimmt),
(10) länderspezifische Nachrichten-Datenbank (TTL 3h, `data/news_by_country.json`) mit Abrufzeitstempel (`retrieved_at_unix`), (11) Archivierung von Nachrichten älter als 8 Tage aus der Live-DB in eine lokale Markdown-Datei
(tatsächlicher GitHub-Push noch nicht automatisiert — bewusste Entscheidung, dem dauerhaft laufenden Serverprozess keine GitHub-Schreibrechte zu geben; der eigentliche Push erfolgt später manuell über Claude Code), (12) automatische Niveau-Herabstufung bei „einfacher bitte"/„zu schwer" mit Hinweisen zu natürlicher Ausdrucksweise,
(13) automatische Aktivierung der Google-/GitHub-Suche bei erkannter „aktuellste Informationen"-Absicht.
**Noch nicht erledigt**: tatsächlicher Push des Archivs zu GitHub, geplante/automatisierte Ausführung von `news_prune_archive`.

**ภาษาไทย**: ฟีเจอร์ที่เพิ่มวันนี้: (1) การจัดลำดับความสำคัญ AI แบบใส่หมายเลข (#1-3) สำหรับผู้ดูแลระบบเท่านั้น (2) การให้คะแนนอัตโนมัติสำหรับปริศนา "เลข 9 สี่ตัว" (ปรับเครื่องหมายเต็ม/ครึ่งความกว้างและคำภาษาญี่ปุ่นให้เท่ากัน ลืมเฉพาะวงเล็บ = ถูกครึ่งหนึ่ง ลืม ÷9 ทั้งหมด = ผิด)
(3) เมื่อตั้งค่าคีย์ API ของตนเองแล้ว จะไม่ใช้ AI ที่แชร์บนเว็บร่วมด้วย (ใช้คีย์ของตนเองแบบเอกสิทธิ์) (4) เพิ่มภาษาไทย เวียดนาม ฟิลิปปินส์ พม่า เคิร์ด ตุรกี และโรมันช์ เป็นภาษาที่เรียนได้ (พร้อมข้อมูลวัฒนธรรม)
(5) บันทึกการตั้งค่าภาษาที่เรียน/ภาษาตอบกลับ/ระดับ ข้ามอุปกรณ์ PC/มือถือ/แท็บเล็ต (6) ลิงก์ค้นหารูปภาพ Google ในคู่มือหัวข้อ (7) เปิดใช้การค้นหา Google อัตโนมัติเมื่อความมั่นใจในการพิมพ์/เสียง/การแปล/ความรู้ของ AI ต่ำ (แสดงเหตุผลให้ผู้ใช้เห็น)
(8) โหมดผสมหลายภาษาพร้อมกัน 3-4 ภาษา (hybrid3/hybrid4) (9) แก้ไขบั๊กที่ฟีเจอร์ "ข่าววันนี้" ใช้งานไม่ได้เลยบนเว็บสาธารณะ (เพิ่มเส้นทาง `/v1/public/news/for?country=...` เลือกประเทศตามภาษาของคำถาม)
(10) ฐานข้อมูลข่าวสรุปรายประเทศ (TTL 3 ชั่วโมง `data/news_by_country.json`) พร้อมบันทึกเวลาดึงข้อมูล (`retrieved_at_unix`) (11) เก็บถาวรข่าวที่เก่ากว่า 8 วันออกจากฐานข้อมูลไปเป็นไฟล์ Markdown
(ยังไม่ได้ทำการ push ไปยัง GitHub จริง — เป็นการตัดสินใจโดยเจตนาที่จะไม่ให้สิทธิ์เขียน GitHub แก่โพรเซสเซิร์ฟเวอร์ที่ทำงานตลอดเวลา การ push จริงจะทำผ่าน Claude Code ในภายหลัง) (12) ลดระดับความยากอัตโนมัติเมื่อผู้ใช้พูดว่า "ง่ายกว่านี้" หรือ "ยากเกินไป" พร้อมคำแนะนำสำนวนแบบเจ้าของภาษา
(13) เปิดใช้การค้นหา Google/GitHub อัตโนมัติเมื่อตรวจพบความต้องการ "ข้อมูลล่าสุด"
**ยังไม่เสร็จ**: การ push คลังข่าวจริงไปยัง GitHub และระบบอัตโนมัติ/ตั้งเวลาสำหรับ `news_prune_archive`

## v1.3.0(2026-10-10): かすれ補正・字形照合・AI文脈補完の拡張 / v1.3.0: faded-text rescue, glyph matching, extended AI context completion

### 日本語
- OCR の補完・字形照合の API を追加: `POST /v1/ocr/scan` / `propose` / `fill`(`return_all` / `use_web` / `lm_candidates`)/ `glyph-rank`、`GET /v1/ocr/charset?n=`。いずれも言語モデル(`/v1/qwen/install` → `/v1/qwen/select`)が必要(無いとき 503。`glyph-rank` は `extra_chars` だけでも動く)。
- 実装: `src/ocr_fill.rs`(走査・提案・採点・検索・連続 1〜4 文字。採点は最大 8 候補・後ろ文脈 8 文字)、`src/ocr_glyph.rs`(字形の照合 = `opencuda_blas::sgemm`、共有クレート `RPoem/open-runo-glyph`)、`src/qwen_generation.rs`(`score_texts` / `top_next_texts` / `scan_text` / `common_chars`)、`src/web_search.rs`(`snippets_via_aruaru_search`)。
- 検索: `ARUARU_LLM_SEARCH_URL`(既定 `http://127.0.0.1:4610` = `aruaru-search`)。試験は `cargo test --bin aruaru-llm ocr_`(20 件)、速度は `cargo test --release --bin aruaru-llm bench_sgemm -- --ignored --nocapture`(字形 1 升 約 14 ms)。
- 測定: 補完はこれまでの試験で「害はないが上積みも無く遅い」(1 か所 10〜20 秒、Qwen2.5-1.5B・CPU)。既定オフ・実験的。詳細は `pdf-r2l-rs/PORTING.md`。
- **VPS 本番**: `/v1/ocr`・`/v1/ocr/fill` は反映済み。v1.3.0 の追加分(`/scan`・`/propose`・`/glyph-rank`・`/charset`)も 2026-10-10 に反映(Qwen 未導入のため補完系は 503 が正常。VPS は 4 コア・RAM 3.6GB)。バックアップ: `/root/aruaru-llm.bin.bak-20261010`。トークンは `/root/aruaru-llm/.env.ocr`(git 管理外)。

### English
- Added OCR completion / glyph-matching APIs: `POST /v1/ocr/scan` / `propose` / `fill` (`return_all` / `use_web` / `lm_candidates`) / `glyph-rank`, `GET /v1/ocr/charset?n=`. All need a language model (`/v1/qwen/install` then `/v1/qwen/select`; 503 without one — `glyph-rank` works with just `extra_chars`).
- Code: `src/ocr_fill.rs` (scan / propose / score / search / 1–4 character spans; scoring uses at most 8 candidates and 8 characters of following context), `src/ocr_glyph.rs` (glyph matching = `opencuda_blas::sgemm`, shared crate `RPoem/open-runo-glyph`), `src/qwen_generation.rs` (`score_texts` / `top_next_texts` / `scan_text` / `common_chars`), `src/web_search.rs` (`snippets_via_aruaru_search`).
- Search: `ARUARU_LLM_SEARCH_URL` (default `http://127.0.0.1:4610` = `aruaru-search`). Tests: `cargo test --bin aruaru-llm ocr_` (20 tests); speed: `cargo test --release --bin aruaru-llm bench_sgemm -- --ignored --nocapture` (~14 ms per glyph cell).
- Measurements: in our tests completion does no harm but adds nothing and is slow (10–20 s per spot, Qwen2.5-1.5B on CPU). Off by default, experimental. See `pdf-r2l-rs/PORTING.md`.
- **Production VPS**: `/v1/ocr` and `/v1/ocr/fill` were deployed earlier; the v1.3.0 additions (`/scan`, `/propose`, `/glyph-rank`, `/charset`) were deployed on 2026-10-10 (503 is expected without a model; the VPS has 4 cores / 3.6 GB RAM). Backup: `/root/aruaru-llm.bin.bak-20261010`. The token is in `/root/aruaru-llm/.env.ocr` (not in git).

## お引越し手順(VPS再構成) / Migration runbook (rebuilding the VPS)

**日本語**
1. 必要物: `git` `jq` `curl` と Rust(`~/.cargo/bin`)。兄弟ディレクトリに依存リポジトリ(`/root/RPoem`→`/root/repository/RPoem`、`/root/open-cuda`→`/root/repository/open-cuda`)。
2. `git clone https://github.com/aon-co-jp/aruaru-llm /root/aruaru-llm` → `cargo build --release`。
3. 秘密を別経路で復元(Gitに無い): `/root/aruaru-llm/.env.google-search` `.env.providers` `.env.ocr`、`~/.git-credentials`(open-englishへpushできるPAT)。
4. `aruaru-llm.service`(WorkingDirectory=`/root/aruaru-llm`、ExecStart=`target/release/aruaru-llm`、`ARUARU_LLM_BIND=127.0.0.1:4600`)を設置して起動。`deploy/install-knowledge-sync.sh`で知識退避タイマーを設置。
5. **知識は自動で戻る**: 起動直後のログに`knowledge sync from ...: N new entr(ies) merged`が出る。`curl localhost:4600/v1/knowledge/search`で件数を確認。
6. 戻らないもの(別途): ニュースの生きているDB(`data/news_by_country.json`、見出しは`open-english-news-archive`に退避済み)、モデルの重み(再ダウンロード)、秘密。
確認済み(2026-10-06): GitHubのみからの復元、WEB停止時のGitHub切替、タイマー発火によるpush。VPS丸ごとの再構成そのものの通し試験は未実施。

**English**
1. Needs `git`, `jq`, `curl`, Rust, and sibling dependency repos (`/root/RPoem`, `/root/open-cuda`).
2. `git clone https://github.com/aon-co-jp/aruaru-llm /root/aruaru-llm`, then `cargo build --release`.
3. Restore secrets out of band (not in Git): `.env.google-search`, `.env.providers`, `.env.ocr`, `~/.git-credentials` (a PAT that can push to open-english).
4. Install `aruaru-llm.service` (WorkingDirectory `/root/aruaru-llm`, ExecStart `target/release/aruaru-llm`, `ARUARU_LLM_BIND=127.0.0.1:4600`) and start it; run `deploy/install-knowledge-sync.sh` for the backup timer.
5. **Knowledge restores itself**: look for `knowledge sync from ...: N new entr(ies) merged` in the log; check the count with `curl localhost:4600/v1/knowledge/search`.
6. Not restored automatically: the live news DB (headlines are archived in `open-english-news-archive`), model weights (re-download), secrets.
Verified (2026-10-06): restore from GitHub only, GitHub fallback when the web source fails, push fired by the timer. A full from-scratch VPS rebuild has **not** been rehearsed.

## 知識の日本語検索の強化・AI学習コメントの学習とGitHub自動バックアップ(2026-10-08)
- **日本語検索**: `knowledge.rs`の`words()`が、連続するCJK文字を2文字ずつの断片(バイグラム)で比べるようにした(英数字の語は従来どおり)。以前は日本語の文が1語に潰れ、ほぼ拾えなかった。テスト3件合格(`cargo test knowledge::`)。
- **学習**: `audiocafe.tokyo`のPHPが`POST /v1/knowledge/add`で、検証済みの価格・AIの誤りの訂正・「料金は推測で書かない」ルールを教える。AIが書いた価格欄は24件中23件が実価格と不一致だったため。
- **GitHub自動バックアップ**: `knowledge-sync-push`(6時間ごと+PHPクロール直後)が`open-english/data/knowledge/knowledge.json`へ保存。起動時に`sync_from_remote`で復元。空のストアでの復元テスト合格(19件を18秒)。
- **お引越し**: 知識はGitHubから自動復元される。復元されないのは`.env.providers`等のAPIキーだけ(手動で再配置)。systemdの実物は`audiocafe-tokyo`の`deploy/vps/`。
- 注意: 知識は公開リポジトリに保存されるため、公開してよい内容だけを入れる。

## Better Japanese knowledge search, AI-comment learning and automatic GitHub backup (2026-10-08)
- **Japanese search**: `words()` in `knowledge.rs` now compares runs of CJK characters as overlapping 2-character fragments (bigrams); alphanumeric words behave as before. Previously a Japanese sentence collapsed into one token and was almost never matched. 3 tests pass (`cargo test knowledge::`).
- **Learning**: the PHP of `audiocafe.tokyo` teaches verified prices, corrections of the AI's mistakes and the rule "never guess prices" via `POST /v1/knowledge/add` (23 of 24 AI-written prices disagreed with the real ones).
- **Automatic GitHub backup**: `knowledge-sync-push` (every 6 h and right after the PHP crawl) saves to `open-english/data/knowledge/knowledge.json`; `sync_from_remote` restores it at start-up. Restore test on an empty store passed (19 entries in 18 s).
- **Moving servers**: knowledge restores itself from GitHub. Only the API keys (`.env.providers` etc.) must be placed by hand. The real systemd files are in `deploy/vps/` of `audiocafe-tokyo`.
- Note: knowledge is stored in a public repository, so only put publishable content in it.

## JSON処理の使用方針: `parse_secure_sonic`(速い型+安全)と`sonic-rs`は使える所では全て使う(2026-10-14、ユーザー指示)
正本は[`RJSON`](https://github.com/aon-co-jp/RJSON)(`README.md`・`PORTING.md`)。

**方針**: JSONを読む所は、使える所では**全て** `rjson`(RJSON)の `parse_secure_sonic`(`fast`機能、結果は`sonic_rs::Value`)を使う。
`sonic-rs` を直接使える所(型付き構造体への読み込みなど)も同様。使えない所は `parse_secure`(結果は`serde_json::Value`)を使う。
外部から来る信頼できない入力(HTTP本文・ネットワーク越しのファイル・アップロード)は、**必ずサイズ・深さ・重複キーの上限つき**で読む。

**実測(7 MB・4万件)**: `serde_json` 200 ms / `parse_secure` 217 ms / **`parse_secure_sonic` 83 ms(約2.4倍速い、防御込み)** / `sonic-rs`そのまま 33 ms(約6倍、防御なし)。
`serde_json::Value`に読む限りSIMDでもほぼ速くならない(188 ms)。**速さの源は、結果を連続した領域に詰め込む値の型**。

**使える所 / 使えない所**
- ✅ 読み取り中心で、JSONを大きく・頻繁に読む所(キャッシュJSON、設定、APIの応答、ログ、インデックス)。
- ✅ 外部からの入力の入口(速さより防御が目的。`parse_secure`でも可)。
- ⚠️ `serde_json::Value`を関数間で受け渡している既存コードは、型を`sonic_rs::Value`に直す書き換えが要る(`JsonValueTrait`/`JsonContainerTrait`のメソッド)。書き換えずに`serde_json::Value`へ読むと速くならない。
- ❌ WASM(`rjson::light`、依存ゼロ)、PHP/JavaScript側のJSON処理(Rustの部品は使えない)。
- 注意: 依存先の`sonic-rs`は内部で`unsafe`を使う(自前コードに`unsafe`は無い)。小さなJSON(数KB)では体感差が出ない。速度目的の書き換えは、実測で効く所から。

**導入**: `Cargo.toml`に `rjson = { path = "../RJSON", features = ["fast"] }`。使用例は`RJSON/README.md`。

**このリポジトリでの適用状況**: `knowledge::sync_from_remote`(外部取り込み)は`parse_secure`に適用済み。ほかは未適用(方針のみ)。次の対象: 検索インデックス・ロード時のJSON。

## JSON handling policy: use `parse_secure_sonic` (fast type + secure) and `sonic-rs` everywhere they can be used (2026-10-14, user instruction)
The source of truth is [`RJSON`](https://github.com/aon-co-jp/RJSON) (`README.md`, `PORTING.md`).

**Policy**: wherever JSON is read, use `parse_secure_sonic` from `rjson` (RJSON, the `fast` feature; the result is `sonic_rs::Value`) **everywhere it can be used**.
Use `sonic-rs` directly where possible too (e.g. reading into typed structs). Where it cannot be used, use `parse_secure` (result: `serde_json::Value`).
Untrusted input from outside (HTTP bodies, files over the network, uploads) **must always be read with size / depth / duplicate-key limits**.

**Measured (7 MB, 40,000 records)**: `serde_json` 200 ms / `parse_secure` 217 ms / **`parse_secure_sonic` 83 ms (about 2.4x faster, with the defences)** / raw `sonic-rs` 33 ms (about 6x, no defences).
Reading into `serde_json::Value` gives almost no speed-up even with SIMD (188 ms). **The speed comes from the value type that packs the result into contiguous memory.**

**Where it can / cannot be used**
- ✅ Read-heavy code that parses large or frequent JSON (cache JSON, config, API responses, logs, indexes).
- ✅ Entrances for outside input (the goal there is defence rather than speed; `parse_secure` is fine).
- ⚠️ Existing code that passes `serde_json::Value` between functions needs its type changed to `sonic_rs::Value` (methods from `JsonValueTrait` / `JsonContainerTrait`). Reading into `serde_json::Value` without that change is not faster.
- ❌ WASM (`rjson::light`, zero dependencies) and the JSON handling on the PHP / JavaScript side (Rust components cannot be used there).
- Note: the `sonic-rs` dependency uses `unsafe` internally (our own code has none). For small JSON (a few KB) the difference is not noticeable; do speed-motivated rewrites where measurements show a benefit.

**Adoption**: in `Cargo.toml`, `rjson = { path = "../RJSON", features = ["fast"] }`. Example in `RJSON/README.md`.

**Status in this repository**: `knowledge::sync_from_remote` (outside import) already uses `parse_secure`. Everything else is not yet applied (policy only). Next targets: search indexes and JSON loaded at start-up.

## API 方針: REST 全廃・gRPC / Connect へ (2026-11-04)

### 日本語
- **REST は全廃する。新しい API は REST で作らない。** ブラウザや `curl` から呼ぶ API は **Connect の単純呼び出し**(`POST /<パッケージ>.<Service>/<Method>`、`content-type: application/json`、本文は JSON)、サービス間は **gRPC / gRPC-web**(RPoem の管理API `open_runo.admin.v1.Admin` と同じ流儀)。ストリーミングは、必要になってから。
- **既存の REST は、触るときに順に移す。** 移したら旧 REST の経路は消す。移行が終わるまで残るが、**新規には追加しない**。
- **JSON は RJSON に統一**する(読み込みは `from_str_secure` / `parse_secure` でサイズ・深さ・重複キーの上限つき、書き出しは `rjson::fast`)。ブラウザの WASM に `prost` は入れない(サイズが増えるため)。
- **例外(自分たちの API ではなく、相手の規格が決めているもの)**: ACME、OAuth/OIDC のコールバック、第三者(GitHub など)からの Webhook、ヘルスチェック、静的ファイル配信、OTLP など。これらは規格どおりの HTTP を受ける。
- 参考実装: `RPoem`(`open_runo.admin.v1.Admin`)、`open-easy-web`(`server/src/connect.rs`、`proto/open_easy_web/admin/v1/admin.proto`)。
- ※ このリポジトリのコードが既に方針どおりかどうかは、各リポジトリの現状による。この節は方針の記録であり、コードの変更を意味しない。

### English
- **REST is being abolished. New APIs are not built as REST.** APIs called from browsers or `curl` use **Connect unary calls** (`POST /<package>.<Service>/<Method>`, `content-type: application/json`, JSON body); service-to-service calls use **gRPC / gRPC-web** (the same style as RPoem's admin API `open_runo.admin.v1.Admin`). Streaming only when it is actually needed.
- **Existing REST endpoints are migrated one by one, when they are touched.** The old REST route is removed once migrated. Until migration is finished they remain, but **no new ones are added**.
- **JSON is unified on RJSON**: reading with `from_str_secure` / `parse_secure` (size, depth and duplicate-key limits), writing with `rjson::fast`. `prost` is not put into browser WASM (it would grow the binary).
- **Exceptions (shapes dictated by someone else's standard, not our own API)**: ACME, OAuth/OIDC callbacks, webhooks from third parties (e.g. GitHub), health checks, static file serving, OTLP, and so on. These accept plain HTTP as the standard requires.
- Reference implementations: `RPoem` (`open_runo.admin.v1.Admin`) and `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Note: whether the code in a given repository already follows this policy depends on that repository. This section records the policy; it does not mean the code has been changed.

### Deutsch (KI-Übersetzung, redaktionell überarbeitet; noch nicht von Muttersprachlern geprüft)
- **REST wird vollständig abgeschafft; neue APIs entstehen nicht mehr als REST.** APIs, die aus dem Browser oder per `curl` aufgerufen werden, verwenden **unäre Connect-Aufrufe** (`POST /<Paket>.<Service>/<Methode>`, `content-type: application/json`, JSON-Body). Zwischen Diensten kommen **gRPC bzw. gRPC-web** zum Einsatz, im selben Stil wie die Admin-API von RPoem (`open_runo.admin.v1.Admin`). Streaming wird erst ergänzt, wenn es tatsächlich gebraucht wird.
- **Bestehende REST-Endpunkte werden schrittweise umgestellt, und zwar immer dann, wenn man ohnehin an ihnen arbeitet.** Sobald ein Endpunkt umgestellt ist, wird die alte REST-Route entfernt. Bis zum Abschluss der Migration bleiben die übrigen bestehen, es werden aber **keine neuen mehr hinzugefügt**.
- **JSON wird einheitlich über RJSON verarbeitet**: Gelesen wird mit `from_str_secure` bzw. `parse_secure` (mit Obergrenzen für Größe, Verschachtelungstiefe und doppelte Schlüssel), geschrieben mit `rjson::fast`. `prost` wird nicht in das Browser-WASM aufgenommen, da es die Datei vergrößern würde.
- **Ausnahmen (Schnittstellen, deren Form ein fremder Standard vorgibt und die nicht zu unserer eigenen API gehören)**: ACME, OAuth/OIDC-Callbacks, Webhooks von Drittanbietern (z. B. GitHub), Health-Checks, die Auslieferung statischer Dateien, OTLP und Ähnliches. Diese nehmen, wie vom jeweiligen Standard verlangt, gewöhnliches HTTP entgegen.
- Referenzimplementierungen: `RPoem` (`open_runo.admin.v1.Admin`) und `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Hinweis: Ob der Code eines einzelnen Repositorys diese Richtlinie bereits erfüllt, hängt vom jeweiligen Repository ab. Dieser Abschnitt dokumentiert lediglich die Richtlinie; er besagt nicht, dass der Code schon angepasst wurde.

### Русский (перевод выполнен с помощью ИИ и отредактирован; носителями языка пока не проверен)
- **От REST мы полностью отказываемся; новые API больше не создаются в стиле REST.** API, к которым обращаются из браузера или через `curl`, используют **унарные вызовы Connect** (`POST /<пакет>.<Service>/<Method>`, `content-type: application/json`, тело запроса — JSON). Для взаимодействия между сервисами применяются **gRPC и gRPC-web** — в том же стиле, что и административный API RPoem (`open_runo.admin.v1.Admin`). Потоковая передача данных добавляется лишь тогда, когда в ней действительно возникает необходимость.
- **Существующие REST-эндпоинты переводятся поэтапно — по мере того, как с ними приходится работать.** После перевода старый REST-маршрут удаляется. Пока миграция не завершена, оставшиеся эндпоинты сохраняются, но **новые не добавляются**.
- **Работа с JSON унифицирована на основе RJSON**: чтение — через `from_str_secure` или `parse_secure` (с ограничениями на размер, глубину вложенности и повторяющиеся ключи), запись — через `rjson::fast`. `prost` в браузерный WASM не включается, поскольку это увеличило бы размер файла.
- **Исключения (интерфейсы, форму которых определяет чужой стандарт, а не наш собственный API)**: ACME, обратные вызовы OAuth/OIDC, вебхуки сторонних сервисов (например, GitHub), проверки работоспособности, раздача статических файлов, OTLP и тому подобное. Такие интерфейсы принимают обычный HTTP, как того требует соответствующий стандарт.
- Эталонные реализации: `RPoem` (`open_runo.admin.v1.Admin`) и `open-easy-web` (`server/src/connect.rs`, `proto/open_easy_web/admin/v1/admin.proto`).
- Примечание: соответствует ли код конкретного репозитория этой политике, зависит от самого репозитория. Данный раздел лишь фиксирует политику и не означает, что код уже изменён.

## 本番の一括切り替え手順書 (Connect移行, 2026-11-05)
前提: 呼び出し元が `connect-migration` に対応済み(`CLAUDE.md` の一覧と、引き継ぎメモの表で確認)。新旧の両対応は作らない(恒久化を避ける)。切り替え窓は数分。
1. **事前確認**: 各呼び出し元の master/main に Connect 対応コミットがあること(`gh api repos/aon-co-jp/<repo>/commits`)。VPS の呼び出し元サービスは、入れ替え用バイナリ/ファイルを先に VPS へ置いておく(まだ起動しない)。
2. **ビルド**: WSL で `cargo build --release`(VPS ではビルドしない)。`objdump -T` で glibc 2.39 以下を確認。
3. **バックアップ**: VPS の `/root/repository/aruaru-llm` の現バイナリを `.bak-YYYYMMDD` に退避(`systemctl cat` は秘密を伏せて見る)。
4. **入れ替え(順に、各段で確認)**: aruaru-llm を scp→置換→`systemctl restart aruaru-llm.service`→`curl -s -X POST localhost:4600/aruaru_llm.v1.Llm/Runtime -d '{}'` が 200 → すぐに呼び出し元(aruaru-search、audiocafe-tokyo-rust、open-english/maid-cafe-english、version-control)を順に入れ替えて再起動。
5. **確認**: 旧経路 `curl -o /dev/null -w '%{http_code}' localhost:4600/v1/chat -X POST -d '{}'` が 404、各サービスの画面/ログで aruaru-llm 呼び出しが 200。
6. **ロールバック**: 4 の途中で失敗したら、`.bak` を戻して該当サービスを再起動(aruaru-llm を戻す場合は、既に入れ替えた呼び出し元も一つ前に戻す)。
7. 成功後に `connect-migration` を main へマージ(強制pushしない)。クライアント配布物(aruaru-IME・pdf-r2l-rs・Android)は旧版が壊れるので、更新の案内を出す。
## API 方針の補足: 用語の整理と使い分け (2026-11-04)

### 日本語
**1つに統一するものではなく、別の層の話です。** 「REST の代わり」になるのは Connect・gRPC・GraphQL だけで、WASM は画面を作る技術です。

| 用語 | 何か | REST の代わりか |
|---|---|---|
| REST | URL と HTTP メソッドで操作を表す API の作り方 | 全廃する側 |
| **Connect** | `POST /サービス名/メソッド名` に JSON を送る形式。`curl` でもブラウザの `fetch` でも呼べる | はい(**採用**) |
| **gRPC** | 同じ「サービス/メソッド」の考え方を、バイナリ(protobuf)と HTTP/2 で行う形式。速く、ストリーミングも得意 | はい(**サービス同士に採用**) |
| gRPC-web | gRPC のブラウザ向けの変形版 | はい(必要なら) |
| GraphQL | 欲しい項目を問い合わせる形式 | 一部だけ(**問い合わせ(読み取り)専用**) |
| WASM | Rust をブラウザの中で動かす仕組み | いいえ(画面を作る技術) |

- **ブラウザの画面や `curl` から呼ぶ API は Connect**(POST、JSON を RJSON で読み書き)。ブラウザの WASM は素の gRPC を話せず、Connect なら `fetch` のままで、`prost` を足さずに済む(画面のサイズも増えない)。
- **サービス同士の通信(サーバー間、重い処理、ストリーミング)は gRPC。** 多くは Connect で足りるので、ストリーミングが必要になった所だけ gRPC に上げる。
- **GraphQL は、まとめて問い合わせたいときの読み取り専用。** 書き込み(操作)には使わない。
- **WASM は画面を作る技術として、そのまま使う。** 画面から呼ぶ API が Connect になっただけ。
- 外部の規格が形を決めるもの(ACME、OAuth のコールバック、第三者の Webhook、ヘルスチェック、静的ファイル、OTLP)は、規格どおりの HTTP のまま。
- **迷ったら Connect。**

### English
**These are not alternatives to unify; they sit at different layers.** Only Connect, gRPC and GraphQL can replace REST; WASM is a way to build the UI.

| Term | What it is | Replaces REST? |
|---|---|---|
| REST | API style that expresses operations through URLs and HTTP methods | The thing being abolished |
| **Connect** | `POST /Service/Method` with a JSON body; callable from `curl` and from a browser `fetch` | Yes (**adopted**) |
| **gRPC** | The same service/method idea over binary (protobuf) and HTTP/2; fast, good at streaming | Yes (**for service-to-service**) |
| gRPC-web | A browser-friendly variant of gRPC | Yes (if needed) |
| GraphQL | A query language: ask for exactly the fields you want | Partly (**read-only queries**) |
| WASM | Runs Rust inside the browser | No (a UI technology) |

- **APIs called from browser screens or `curl` use Connect** (POST, JSON read and written with RJSON). Browser WASM cannot speak plain gRPC; with Connect it stays a `fetch`, and `prost` is not needed (the binary does not grow).
- **Service-to-service calls (server to server, heavy work, streaming) use gRPC.** Connect is enough in most places; move a call to gRPC only where streaming is actually needed.
- **GraphQL is read-only**, for queries that gather several pieces of data. It is not used for writes (operations).
- **WASM stays as the way to build the UI.** The API it calls simply became Connect.
- Interfaces whose shape an outside standard dictates (ACME, OAuth callbacks, third-party webhooks, health checks, static files, OTLP) stay plain HTTP.
- **When in doubt, use Connect.**

### Deutsch (KI-Übersetzung, sprachlich überarbeitet; noch nicht von Muttersprachlern geprüft)
**Es geht nicht darum, eine einzige Technik auszuwählen – die Begriffe liegen auf unterschiedlichen Ebenen.** Als Ersatz für REST kommen nur Connect, gRPC und GraphQL in Frage; WASM dagegen ist eine Technik, mit der die Benutzeroberfläche gebaut wird.

| Begriff | Was ist das? | Ersatz für REST? |
|---|---|---|
| REST | Ein API-Stil, bei dem Operationen über URLs und HTTP-Methoden ausgedrückt werden | wird abgeschafft |
| **Connect** | `POST /Dienst/Methode` mit JSON im Body; aufrufbar mit `curl` ebenso wie mit `fetch` im Browser | ja (**gewählt**) |
| **gRPC** | Dasselbe Prinzip aus Dienst und Methode, aber über binäres protobuf und HTTP/2; schnell und gut für Streaming geeignet | ja (**zwischen Diensten**) |
| gRPC-web | Eine für den Browser angepasste Variante von gRPC | ja (bei Bedarf) |
| GraphQL | Abfragesprache, mit der man genau die benötigten Felder anfordert | teilweise (**nur für lesende Abfragen**) |
| WASM | Führt Rust-Code direkt im Browser aus | nein (Technik für die Oberfläche) |

- **APIs, die von Browseroberflächen oder per `curl` aufgerufen werden, verwenden Connect** (POST; JSON wird mit RJSON gelesen und geschrieben). WASM im Browser kann kein reines gRPC sprechen. Mit Connect bleibt es bei einem gewöhnlichen `fetch`, und `prost` ist nicht nötig – die WASM-Datei wird dadurch nicht größer.
- **Für die Kommunikation zwischen Diensten (Server zu Server, rechenintensive Aufgaben, Streaming) wird gRPC eingesetzt.** In den meisten Fällen reicht Connect aus; auf gRPC wird nur dort umgestellt, wo Streaming tatsächlich gebraucht wird.
- **GraphQL dient ausschließlich lesenden Abfragen**, wenn mehrere Informationen gebündelt abgefragt werden sollen. Für Schreibzugriffe (Operationen) wird es nicht verwendet.
- **WASM bleibt die Technik für die Oberfläche.** Geändert hat sich lediglich, dass die aufgerufene API nun auf Connect beruht.
- Schnittstellen, deren Form durch einen externen Standard festgelegt ist (ACME, OAuth-Callbacks, Webhooks von Drittanbietern, Health-Checks, statische Dateien, OTLP), bleiben gewöhnliches HTTP.
- **Im Zweifel: Connect.**

### Русский (перевод выполнен с помощью ИИ и литературно отредактирован; носителями языка пока не проверен)
**Это не варианты, из которых нужно выбрать один, а технологии разных уровней.** Заменить REST могут только Connect, gRPC и GraphQL; WASM же — это способ создания пользовательского интерфейса.

| Термин | Что это | Заменяет REST? |
|---|---|---|
| REST | Стиль построения API, при котором операции выражаются через URL и HTTP-методы | отменяется |
| **Connect** | `POST /Сервис/Метод` с телом в формате JSON; вызывается как из `curl`, так и из браузерного `fetch` | да (**выбран**) |
| **gRPC** | Тот же принцип «сервис — метод», но поверх двоичного формата protobuf и HTTP/2; работает быстро и хорошо подходит для потоковой передачи | да (**для связи между сервисами**) |
| gRPC-web | Адаптированный для браузера вариант gRPC | да (при необходимости) |
| GraphQL | Язык запросов: клиент запрашивает ровно те поля, которые ему нужны | частично (**только запросы на чтение**) |
| WASM | Позволяет выполнять код на Rust прямо в браузере | нет (технология для интерфейса) |

- **API, которые вызываются из браузерных интерфейсов или через `curl`, строятся на Connect** (POST; JSON читается и записывается через RJSON). Браузерный WASM не умеет работать с «чистым» gRPC. С Connect достаточно обычного `fetch`, а `prost` не требуется — размер WASM-файла не увеличивается.
- **Для обмена между сервисами (сервер — сервер, ресурсоёмкие задачи, потоковая передача) применяется gRPC.** В большинстве случаев достаточно Connect; на gRPC переходят только там, где потоковая передача действительно необходима.
- **GraphQL используется только для чтения**, когда нужно получить сразу несколько связанных данных. Для записи (операций) он не применяется.
- **WASM по-прежнему остаётся технологией для интерфейса.** Изменилось лишь то, что вызываемый им API теперь построен на Connect.
- Интерфейсы, форма которых задана внешним стандартом (ACME, обратные вызовы OAuth, вебхуки сторонних сервисов, проверки работоспособности, статические файлы, OTLP), остаются обычным HTTP.
- **Если есть сомнения — выбирайте Connect.**

### 本番切り替え 実施記録 (2026-11-05)
- aruaru-llm(connect-migration)と呼び出し元6サービス(aruaru-search〈VPS現行+呼び出しのみConnect〉・audiocafe-tokyo-rust・e-gov-server・open-english(+demo)・realdata-pro・open-easy-web)を一括入れ替え。PHP(audiocafe aruaru/index.php)と3スクリプトも更新。
- 確認: Runtime 200・旧`/v1/runtime` 404・全サービスactive。初回は起動待ち不足でスクリプトが自動ロールバックし、起動待ちを足して再実施し成功。
- バックアップは VPS の `/root/cutover-20261105/bak`。aruaru-ime-daemon(/opt)は未入れ替え。

## 本番切り替えの実施記録 (2026-11-05)

- aruaru-llm(`connect-migration` をWSLでリリースビルド、glibc 2.39)を VPS に反映。同時に realdata-pro・aruaru-jobs・version-control のバイナリ、audiocafe-tokyo(PHP, ff-pull)、diet_crawl.py、スクリプト3本を入れ替え。バックアップは各ファイルの `.bak-20261105`。
- 初回は起動待ち(ウォームアップ)が8秒では足りず自動ロールバック→待ちを最大120秒に伸ばして再実行し成功。Runtime 200・旧 `/v1/chat` 404・healthz 200・KnowledgeSearch 200、各サービス active、直近3分のエラー0。
- main へのマージは未実施(別途判断)。

## 2026-11-06 依存更新(version-control通知) / Dependency update

**日本語**: 直接依存を更新: `reqwest` 0.12→0.13(feature `rustls-tls`→`rustls`)、`rand` 0.8→0.10(`thread_rng`→`rng()`、`SliceRandom`→`IndexedRandom`)、`sonic-rs` 0.3→0.5、`base64` 0.22→0.23、`sha2` 0.10→0.11。`zstd-sys` は 2.1.2 へ(RUSTSEC-2026-0410 解消)。`cargo build`・`cargo test`(183件)通過。
**直せないもの(上流待ち)**: `h2` 0.3.27・`protobuf` 2.28・`zip` 0.6.6・`zstd-safe` 5 は、すべて**オプション機能 `nllb-translate`** の `rust-bert` 0.23.0(crates.io の最新版)が固定している推移的依存(`cached-path`→`reqwest` 0.11→`h2` 0.3、`rust_tokenizers`→`protobuf` 2、`zip` 0.6)で、`Cargo.toml` からは上げられない。既定ビルド(`default = []`)と本番VPSのバイナリには含まれない。解消するには `rust-bert` の新版を待つか、`nllb-translate` を別実装へ置き換える。`sonic-rs` 0.3.17 が `Cargo.lock` に残るのは兄弟リポジトリ(`open-cuda`・`open-web-server`)の固定で、各リポジトリ側で更新する。
**English**: Updated direct deps (reqwest 0.13, rand 0.10, sonic-rs 0.5, base64 0.23, sha2 0.11) and `zstd-sys` 2.1.2; build and 183 tests pass. h2 0.3 / protobuf 2 / zip 0.6 / zstd-safe 5 are pinned by `rust-bert` 0.23.0 (latest on crates.io) behind the optional `nllb-translate` feature; they are not in the default build or the production binary and cannot be bumped from this `Cargo.toml`.

## JSON の読み込みを RJSON の安全モード+sonic-rs に統一(2026-11-06)
方針(`F:\runo\CLAUDE.md`「JSON処理の使用方針」)どおり、信頼できない入力は `rjson::parse_secure_sonic`(SIMD版・サイズ/深さ/重複キーの上限つき)で検査してから型へ読む。
- **重大な発見と修正**: `http_json` の安全な受信(`ResponseJson::json`)は、**実際には一度も働いていなかった**。`reqwest` の `json` 機能は他の依存(RPoem のルーター・OpenTelemetry)がフィーチャを足すと有効になり(フィーチャの統合)、固有メソッド `Response::json` がトレイトの同名メソッドより優先され、`serde_json` で素通しに読まれていた(`JsonHttpError is never constructed` の警告が手掛かり)。メソッド名を **`json_secure()`(受信)/`json_sonic(&body)`(送信)** に変え、全呼び出し(29か所:chat_providers・web_search・github_search・youtube_search・news_geo・self_update・google_search_fallback_health)を置き換えた。これで外部 API の応答は必ず上限・重複キー検査を通る。
- 受信は「検査(`parse_secure_sonic`)→ 型へ直接(`sonic_rs::from_str`)」で、中間の `serde_json::Value` を作らない。知識の取り込み(`knowledge::parse_remote_entries`)・埋め込みの地理データ(`geo_content`)・ニュースのディスク保存(`news_feed`)・OCR の manifest(`ocr_data`)・Connect 入口(`connect.rs`)も同様。`rjson` が返す値は sonic-rs 0.3 の型なので、トレイトは `rjson::fast::sonic_rs` から使う。
- 外から来る HTTP 本文(`Json::from_body`)は RPoem の `open-runo-poem-compat`→`secure_json` 側で処理(重複キー・深さ・16 MiB の検査つき、RPoem の記録を参照)。
- **実測(前後)**: 知識の取り込み 約3.7 MB・2万件(`parse_remote_entries`)が **約70 ms → 約39 ms(約1.8倍)**。`cargo test --release bench_parse_remote_entries -- --ignored --nocapture` で再現。
- 試験: `cargo test` 全通過(183件、モデルのある環境。モデルの無い新規 clone では `scoring`/`security`/`intrusion_detection` の14件がモデル不足で失敗する=従来どおり)。

**VPS 反映(2026-11-06)**: WSL でリリースビルド(`cargo build --release --locked`、既定フィーチャ)→ `objdump -T` で最大 GLIBC_2.39(VPS は 2.39)を確認 → scp → `/root/aruaru-llm/target/release/aruaru-llm.bak-20261106` へバックアップ → 入れ替え → `systemctl restart aruaru-llm` → `/healthz`・`/`・`Generate` が 200 を確認(失敗時は自動で戻す手順)。VPS 上の clone(未コミットの変更あり)には触っていない。戻すには `cp -p aruaru-llm.bak-20261106 aruaru-llm && systemctl restart aruaru-llm`。

**モデルの無い環境の試験(2026-11-06)**: 埋め込みモデル(`models/multilingual-e5-small/`、git に入れていない)を要る14件の試験(`scoring`・`security`・`intrusion_detection`)は、モデルが無いと失敗していた。`scoring::embedding_model_available()` と `skip_without_embedding_model!()` を足し、モデルが無い環境(新規 clone・CI)ではスキップ(理由を標準エラーに出す)、有る環境では従来どおり実行する。確認: `ARUARU_LLM_EMBED_MODEL_DIR=/nonexistent` でもモデルありでも `scoring::`/`security::`/`intrusion_detection::` の15件が全通過。

## 共有基盤としての受付制御(2026-11-09、配備方針「共有基盤は1回だけ導入」)
- 重い推論系のConnect呼び出し(Generate/GenerateSpeculative/GenerateWithSearch/GenerateQwen/GenerateDeepseek/Translate/Transcribe/Ocr系)に`src/admission.rs`の受付制御を追加。同時実行上限(既定2)、サイト別の待ち行列+ラウンドロビン配分、行列長の上限(全体32・サイト別8、超過は即429 `resource_exhausted`)、待ち時間上限30秒(503 `unavailable`)、実行時間上限120秒(504)。時間切れ後も計算が終わるまで枠は返さない。エラーはConnect形式`{code,message}`。
- サイト識別は`x-tenant`ヘッダ→`x-forwarded-host`→`anonymous`。前面のopen-web-serverが付ける前提(直接公開だと偽装で公平配分を回避できる)。環境変数: `ARUARU_LLM_MAX_CONCURRENT`/`_MAX_QUEUE`/`_MAX_QUEUE_PER_TENANT`/`_QUEUE_WAIT_SECS`/`_EXEC_TIMEOUT_SECS`。
- 調査結果: プロセスは1つ(VPS 127.0.0.1:4600)で全サイト共有、重い処理は元から`spawn_blocking`、モデルの二重ロードなし。Chat/Classify等の軽い呼び出しは受付制御の対象外。サイトごとに同梱・個別起動している箇所は見つからなかった。
- 実測(WSL Ubuntu、GPT-2実推論、同時2・行列6・サイト別4・待ち20秒・実行60秒): 単発1件が60秒でタイムアウト(504。推論自体が遅い)。12件同時(A8/B2/C2)では、行列超過が約2.4〜2.7秒で429、行列待ちが約22.5秒で503。公平性は推論が遅すぎて実機では測れず、`admission`の単体測定(同時2・1件100ms、A20件/B3件/C3件を同時投入)で全完了A=1400ms、B=767ms、C=867ms(FIFOなら全て約1400ms)。VPS本番(2026-11-09反映、旧バイナリ`target/release/aruaru-llm.before-20261109adm`)で3サイト同時の2トークン生成は3件とも200。

### Shared-base admission control (2026-11-09)
Heavy Connect calls (Generate*/Translate/Transcribe/Ocr*) pass `src/admission.rs`: max concurrency (default 2), per-site queues served round-robin, queue caps (32 total / 8 per site, overflow = immediate 429), queue wait 30 s (503), execution cap 120 s (504; the slot is freed only when the computation really ends). Site id: `x-tenant` > `x-forwarded-host` > `anonymous` (set by the front open-web-server). Env: `ARUARU_LLM_MAX_CONCURRENT`, `_MAX_QUEUE`, `_MAX_QUEUE_PER_TENANT`, `_QUEUE_WAIT_SECS`, `_EXEC_TIMEOUT_SECS`. Measured: real GPT-2 inference is too slow in WSL for a fairness run (a single call hit the 60 s cap); overflow gave 429 in ~2.5 s, queue timeout 503 in ~22.5 s; the unit-level load test (2 slots, 100 ms jobs, A=20/B=3/C=3) finished A=1400 ms, B=767 ms, C=867 ms vs ~1400 ms under FIFO. Deployed to the VPS 2026-11-09 (3 simultaneous sites: all 200).

## 依存更新の記録: RUSTSEC-2026-0258(h2 0.3.27)(2026-11-11、version-control 通知への対応)
- `h2 0.4.19` → `0.4.20` へ更新(`cargo update -p h2@0.4.19`、`cargo check --locked` 成功)。
- **`h2 0.3.27`(`RUSTSEC-2026-0258`、修正は `>=0.4.16`)は上流が未対応で直せない**: 経路は `rust-bert 0.23.0`(crates.io の最新) → `cached-path ^0.6` → `reqwest 0.11` → `hyper 0.14` → `h2 0.3`。`cached-path` 自体は 0.10.1 まであるが、`rust-bert` が `^0.6` に固定している。
- **影響範囲**: この経路は任意フィーチャ `nllb-translate` のみ(既定ビルド・VPS 本番の `--locked` 既定フィーチャには入らない)。`nllb-translate` を有効にして配備する場合は、この脆弱性(空の DATA フレームの無制限受け入れ=DoS)を承知の上で使うこと。
- 次の手: `rust-bert` の新版(`cached-path` 更新)を待つ。それまで version-control の通知は残る。

### Dependency note: RUSTSEC-2026-0258 (h2 0.3.27) (2026-11-11)
`h2 0.4.19 → 0.4.20` updated. `h2 0.3.27` cannot be fixed here: it comes only via the optional `nllb-translate` feature (`rust-bert 0.23.0`, the latest → `cached-path ^0.6` → `reqwest 0.11` → `hyper 0.14` → `h2 0.3`). Default builds and the VPS production build are unaffected. Wait for a `rust-bert` release that updates `cached-path`.

## 再開用メッセージ(別アカウントで再開する人へ) / Resume message (for the other account)

**日本語(コピーして貼り付け)**:
> 再開するリポジトリ: `aon-co-jp/aruaru-llm`(ローカル`F:\aruaru-llm`、VPSは`ssh conoha`の`/root/aruaru-llm`)と`aon-co-jp/open-english`(新名`maid-cafe-english`、ローカル`F:\open-english`、VPS`/root/easy-web.tokyo/open-english`)。まず両リポジトリの`CLAUDE.md`末尾の「HANDOFF 2026-11-15」を読む。最優先は、VPSで`curl -XPOST localhost:4600/aruaru_llm.v1.Llm/PersonaPrompt -H 'content-type: application/json' -d '{"gender":"male","country":"Japan"}'`を叩いたとき「today's news」の行が出ない原因調査(`src/main.rs`の`persona_prompt`の3秒タイムアウトと`news_geo::fetch_for_country_cached`)。次にAndroid実機確認、VPS再構成の通し試験。ビルドは`PATH`に`%USERPROFILE%\.cargo\bin`を足してから。秘密は`F:\`直下のtxt経由で、値は画面・コミットに出さない。他セッションの未コミット変更(`Cargo.lock`、`data/news-feed-*.json`)は触らない。

**English (paste as is)**:
> Repos to resume: `aon-co-jp/aruaru-llm` (local `F:\aruaru-llm`, VPS `/root/aruaru-llm` via `ssh conoha`) and `aon-co-jp/open-english` (now `maid-cafe-english`; local `F:\open-english`, VPS `/root/easy-web.tokyo/open-english`). First read "HANDOFF 2026-11-15" at the end of each repo's `CLAUDE.md`. Top task: find why `curl -XPOST localhost:4600/aruaru_llm.v1.Llm/PersonaPrompt -H 'content-type: application/json' -d '{"gender":"male","country":"Japan"}'` on the VPS returns no "today's news" line (the 3 s timeout in `persona_prompt` in `src/main.rs`, and `news_geo::fetch_for_country_cached`). Then: a real Android device check, and a from-scratch VPS rebuild rehearsal. Put `%USERPROFILE%\.cargo\bin` on `PATH` to build. Secrets come from txt files at the root of `F:\`; never print or commit values. Do not touch other sessions' uncommitted changes (`Cargo.lock`, `data/news-feed-*.json`).

- **2026-11-15 追記(別アカウントで再開する人へ・リリースとWindows)**: **v0.2.5を公開**(これまで最新リリースv0.2.4は旧REST版で、open-englishのWindowsインストーラーが取得するとConnectが404・チャット502だった)。原因の一つはリリースCIにVulkanシェーダーコンパイラ`glslc`が無かったこと(open-cudaの`opencuda-shader-build`がビルド時に要る)→`release.yml`に導入(Linux=`apt install glslc`、Windows=`choco install vulkan-sdk`+`GITHUB_PATH`)。再取得したWindows版でConnect `Runtime`=200・旧`/v1/runtime`=404を実機確認。**注意**: v0.2.5のコミットに、元から未コミットだった`Cargo.lock`の変更が混入(CI成功、未精査)。リリースCIは`main`へ自動コミット(「update committed Windows installer」)を足すことがあるので、pushの前に`git pull --rebase`。`data/news-feed-*.json`は別作業の未コミットで触らない。再開するリポジトリ=`aon-co-jp/aruaru-llm`(`F:\aruaru-llm`)と`aon-co-jp/open-english`(新名`maid-cafe-english`、`F:\open-english`)。

- **2026-11-15 addendum (for whoever resumes on another account; releases and Windows)**: **v0.2.5 was published** (the previous latest release, v0.2.4, was the old REST build, so open-english's Windows installer got Connect 404 and chat 502). One cause: the release CI lacked the Vulkan shader compiler `glslc` (open-cuda's `opencuda-shader-build` needs it at build time) -> added to `release.yml` (Linux `apt install glslc`; Windows `choco install vulkan-sdk` + `GITHUB_PATH`). With the re-fetched Windows build, Connect `Runtime` = 200 and old `/v1/runtime` = 404 were confirmed on a real PC. **Caveats**: the v0.2.5 commit also swept in a previously uncommitted `Cargo.lock` change (CI passed, not reviewed). The release CI may push an automatic commit to `main` ("update committed Windows installer"), so `git pull --rebase` before pushing. Leave `data/news-feed-*.json` (another task's uncommitted files) alone. Repos to resume: `aon-co-jp/aruaru-llm` (`F:\aruaru-llm`) and `aon-co-jp/open-english` (now `maid-cafe-english`, `F:\open-english`).

## 2026-11-15 再開用メッセージ: 共有基盤の受付制御(別アカウントで再開)
**再開するリポジトリ**: `F:\aruaru-llm`(本体)、`F:\runo`(記録)。`F:\open-cuda`・`F:\open-directx`は判断の記録のみ(コード変更なし)。
**済み**: aruaru-llmに受付制御(`src/admission.rs`、`src/connect.rs`)を実装し、2026-11-09にVPSへ反映(同時2・待ち行列全体32/サイト別8・待ち30秒=503・実行120秒=504・満杯=429、Connect形式)。3サイト同時の生成は全て200。単体の公平性測定はA=1400/B=767/C=867ms。open-cuda/open-directxはライブラリのまま(理由は各`CLAUDE.md`)。コミットはorigin/mainに反映済みを確認。
**未了**: (1)前面open-web-serverが`x-tenant`ヘッダを付けているかの確認(付かないと全サイトが`anonymous`扱い=公平配分が効かない)。(2)実推論での公平性の実測(VPS/WSLのGPT-2は遅く、単発でも60秒超。高速な推論先が要る)。(3)上限値(既定2/32/8)の調整。(4)Chat/Classify等の軽い呼び出しは対象外のまま。
**落とし穴**: VPSではビルドしない(WSLでビルド→glibc<=2.39確認→scp→バックアップ→再起動→自動ロールバック)。`ARUARU_LLM_GPT2_DIR=models/gpt2`が無いとモデルを読めない。シェルスクリプトで`wait`を引数なしで使うとバックグラウンドのサーバーまで待つ。
**そのまま貼る再開用メッセージ**:
> `F:\aruaru-llm/CLAUDE.md`の「共有基盤としての受付制御」と`F:\runo/API-REST-REMAINING-20261106.md`末尾(2026-11-09)を読み、未了(1)`x-tenant`ヘッダの前面付与の実機確認から再開して。VPSではビルドせずWSLでビルドして差し替え、REST新設禁止(Connect)、秘密は出さない。

### 2026-11-15 Resume message: shared-base admission control (resuming on another account)
**Repos to resume**: `F:\aruaru-llm` (code), `F:\runo` (records). `F:\open-cuda` and `F:\open-directx` only hold a decision record (no code change).
**Done**: admission control in aruaru-llm (`src/admission.rs`, `src/connect.rs`), deployed to the VPS on 2026-11-09 (2 concurrent, queue 32 total / 8 per site, 30 s wait = 503, 120 s run = 504, full = 429, Connect-style errors). Three simultaneous sites all got 200. Unit-level fairness: A=1400 / B=767 / C=867 ms. open-cuda / open-directx stay libraries (reasons in each `CLAUDE.md`). The commits are confirmed on origin/main.
**Open**: (1) verify the front open-web-server sets `x-tenant` (otherwise every site is `anonymous` and fairness has no effect); (2) measure fairness with real inference (GPT-2 on the VPS/WSL is slow, >60 s even for one call; needs a fast backend); (3) tune the limits (defaults 2/32/8); (4) light calls (Chat/Classify) are still not governed.
**Pitfalls**: never build on the VPS (build in WSL, check glibc <= 2.39, scp, back up, restart, auto-rollback). Without `ARUARU_LLM_GPT2_DIR=models/gpt2` the model fails to load. A bare `wait` in a shell script also waits for a background server.
**Paste-ready resume message**:
> Read "Shared-base admission control" in `F:\aruaru-llm/CLAUDE.md` and the 2026-11-09 section at the end of `F:\runo/API-REST-REMAINING-20261106.md`, then resume at open item (1): verify on the real front server that `x-tenant` is set. Do not build on the VPS (WSL build then swap), no new REST (Connect only), never print secrets.

## 2026-11-18 OCRフォント配信のConnect化(別アカウントでの再開用)

**日本語**: `GET /v1/ocr/fonts/:name` を廃止し、`POST /aruaru_llm.v1.Llm/OcrFont`(JSON `{name}` → `{name, content_type, sha256, data_base64}`)へ移した。呼び出し側は RPoem の `open-runo-pdf-ocr`(`client.rs`の`font()`、sha256を照合)の1か所のみ。手元で新200・不明名404・旧404を実測、RPoem `open-runo-pdf-ocr` は22件+スモーク1件成功。
- ブランチ(push済み、**mainへ未マージ**): aruaru-llm `ocr-font-connect`(`0de391b`系、`94a9eab`)・RPoem `ocr-font-connect`(`345149a`)。
- **本番は未反映**。VPSの`/root/repository/aruaru-llm`は`c4c94d0`(`28007df`の翻訳ワーカー化より前)なので、`origin/main`をそのまま入れずに、`c4c94d0`へフォント修正だけを載せた`ocr-font-deploy`(`b42fc8c`、ローカルworktree `F:\_work\llm-deploy`、未push)をWSLでリリースビルド中だった(`F:\_workb4.sh`、出力`F:\_workb4.out`)。
- 未了: (1)ビルド成果物をVPSの`/root/aruaru-llm/target/release/aruaru-llm`へバックアップ付きで差し替え(旧は`*.before-*`で残す)、再起動後に`/healthz`・`OcrFont`200・旧404を確認、(2)aruaru-llmとRPoemの`main`へマージ、(3)`version-control`の`exceptions.toml`に入れた`/v1/ocr/fonts/:name`の例外(`879f619`)を戻す、(4)古い版のPDF変換クライアントはフォント取得が失敗する旨の告知。
- 注意: VPSではビルドしない(WSLでビルド→差し替え)。秘密は表示しない。REST新設は不可(Connectのみ)。

**English**: `GET /v1/ocr/fonts/:name` was removed and replaced by `POST /aruaru_llm.v1.Llm/OcrFont` (JSON `{name}` -> `{name, content_type, sha256, data_base64}`). The only caller is RPoem's `open-runo-pdf-ocr` (`font()` in `client.rs`, which verifies sha256). Verified locally: new 200, unknown name 404, old route 404; `open-runo-pdf-ocr` passes 22 tests + 1 smoke test.
- Branches (pushed, **not merged to main**): aruaru-llm `ocr-font-connect` (on `0de391b`, `94a9eab`), RPoem `ocr-font-connect` (`345149a`).
- **Production is not updated.** The VPS clone is at `c4c94d0` (before the `28007df` translate-worker change), so do not deploy `origin/main` as is; a branch `ocr-font-deploy` (`b42fc8c`, local worktree `F:\_work\llm-deploy`, unpushed) carries only the font fix on top of `c4c94d0` and was being release-built in WSL (`F:\_workb4.sh`, output `F:\_workb4.out`).
- Open: (1) swap the build into `/root/aruaru-llm/target/release/aruaru-llm` on the VPS with a backup (keep the old one as `*.before-*`), restart, check `/healthz`, `OcrFont` 200 and old route 404; (2) merge to `main` in aruaru-llm and RPoem; (3) revert the exception entry for `/v1/ocr/fonts/:name` added to `version-control`'s `exceptions.toml` (`879f619`); (4) tell users that old PDF-converter clients can no longer fetch fonts.
- Notes: never build on the VPS (WSL build, then swap); never print secrets; no new REST (Connect only).

**2026-11-18 追記(完了)**: aruaru-llm は `ocr-font-deploy`(`b42fc8c`)のビルドで本番へ差し替え済み(旧バイナリ `/root/aruaru-llm/target/release/aruaru-llm.before-font-20261118`)。本番で `OcrFont` 200・旧経路404・`Runtime` 200・3サービスactiveを実測。上の「本番は未反映」「mainへ未マージ」は解消済み(両リポジトリとも`main`へ取り込み、`version-control`の例外追記も戻した)。残りは古い版のPDF変換クライアントへの告知のみ。
**Update (done)**: aruaru-llm was swapped on the VPS with the `ocr-font-deploy` build (`b42fc8c`; old binary `aruaru-llm.before-font-20261118`). Verified in production: `OcrFont` 200, old route 404, `Runtime` 200, 3 services active. The 'production not updated' / 'not merged' notes above are resolved (both repos merged to `main`, the `version-control` exception entry reverted). Only the notice to old PDF-converter clients remains.

## 2026-11-18 Generate遅延の原因と対策・本番の状態(日本語)
- **原因(ローカルWSLで再現)**: CPU経路のprefillは長さのおよそ2.5乗で遅くなる。GPT-2のBPEはバイト単位で、日本語は1文字あたり2〜3トークン。知識・ニュース文脈でプロンプトが長くなり、8トークンの生成に100秒超かかった(文脈を外すと0.6秒)。スレッド競合ではない(`RAYON_NUM_THREADS`を減らしても変わらず)。
- **対策**: (1)`main`の`4805563`=プロンプト上限64トークン+知識/ニュース文脈の長さ制限、(2)open-cuda `480718f`=小さな行列積・softmaxのrayonオーバーヘッドを避ける直列化。ocr-font-deployの`cd83d8d`(バイト予算のクリップ)は`4805563`と同等のためmainへは取り込まない。
- **本番VPSのバイナリ**: 2つのセッションが同じ日にバイナリを差し替えた。最終的に`main`系(他セッションのビルド)へ戻し、Generate 8トークン5秒・`OcrFont`200・旧経路404・`Runtime`200・active を実測。私のビルドは`aruaru-llm.mine-ctxclip-20261118`、ほかのバックアップ=`.before-font-` / `.before-ctxclip-` / `.before-fastgen-` / `.before-gemmfix-20261118`。
- **次回**: `origin/main`からクリーンビルドして差し替え、Generateを再測定する(未実施)。

## 引っ越し・再開メモ(2026-11-19) / Moving and resuming

**日本語**
- 作業は兄弟リポジトリ(`../RPoem`・`../open-cuda`・`../open-cpu`)が横にある場所で行う(例: `F:\aruaru-llm-auto`)。`F:\_work` の下ではビルドできない。
- ビルド: `cargo build --release`(Windows)。VPSへ入れるにはWSL(Ubuntu、glibc 2.39)でビルドし、バックアップを取ってから差し替える。
- 動作確認: `ARUARU_LLM_BIND=127.0.0.1:18199` で起動し、`POST /aruaru_llm.v1.Llm/ModelsCompatible` と、トップ画面の一覧を見る。
- 再開の最初の一手: GPUを替えた機械で起動して、お勧めモデルが自動で入るか確かめる。

**English**
- Work in a place where the sibling repositories (`../RPoem`, `../open-cuda`, `../open-cpu`) sit next to this one (for example `F:\aruaru-llm-auto`). It does not build under `F:\_work`.
- Build with `cargo build --release` on Windows. For the VPS, build in WSL (Ubuntu, glibc 2.39), take a backup, then swap the binary.
- Check it: start with `ARUARU_LLM_BIND=127.0.0.1:18199`, call `POST /aruaru_llm.v1.Llm/ModelsCompatible`, and open the list on the top page.
- First step when resuming: start it on a machine with a different GPU and see whether the recommended model installs by itself.

## 他の言語 / Other languages (2026-11-19)

### 简体中文

- 请在兄弟仓库(`../RPoem`、`../open-cuda`、`../open-cpu`)就在旁边的位置工作(例如 `F:\aruaru-llm-auto`)。在 `F:\_work` 下无法构建。
- Windows 上用 `cargo build --release` 构建。要部署到 VPS,请在 WSL(Ubuntu,glibc 2.39)中构建,先备份再替换二进制文件。
- 验证:用 `ARUARU_LLM_BIND=127.0.0.1:18199` 启动,调用 `POST /aruaru_llm.v1.Llm/ModelsCompatible`,并查看首页的列表。恢复工作时第一步:在更换了 GPU 的机器上启动,看推荐模型能否自动安装。

### 繁體中文(台灣)

- 請在兄弟儲存庫(`../RPoem`、`../open-cuda`、`../open-cpu`)就在旁邊的位置作業(例如 `F:\aruaru-llm-auto`)。在 `F:\_work` 底下無法建置。
- Windows 上用 `cargo build --release` 建置。要部署到 VPS,請在 WSL(Ubuntu,glibc 2.39)中建置,先備份再替換執行檔。
- 驗證:用 `ARUARU_LLM_BIND=127.0.0.1:18199` 啟動,呼叫 `POST /aruaru_llm.v1.Llm/ModelsCompatible`,並查看首頁的清單。恢復工作時第一步:在更換了 GPU 的機器上啟動,看推薦模型能否自動安裝。

### 한국어

- 형제 저장소(`../RPoem`, `../open-cuda`, `../open-cpu`)가 바로 옆에 있는 곳에서 작업하세요(예: `F:\aruaru-llm-auto`). `F:\_work` 아래에서는 빌드되지 않습니다.
- Windows에서는 `cargo build --release`로 빌드합니다. VPS에 넣을 때는 WSL(Ubuntu, glibc 2.39)에서 빌드하고, 백업을 만든 뒤 바이너리를 교체합니다.
- 확인: `ARUARU_LLM_BIND=127.0.0.1:18199`로 실행해 `POST /aruaru_llm.v1.Llm/ModelsCompatible`를 호출하고 첫 화면의 목록을 봅니다. 작업을 이어받을 때 첫걸음: GPU를 바꾼 기기에서 실행해 추천 모델이 자동으로 설치되는지 확인합니다.

### Deutsch

- Arbeiten Sie dort, wo die Schwester-Repositories (`../RPoem`, `../open-cuda`, `../open-cpu`) direkt daneben liegen (z. B. `F:\aruaru-llm-auto`). Unter `F:\_work` lässt es sich nicht bauen.
- Unter Windows mit `cargo build --release` bauen. Für den VPS in WSL (Ubuntu, glibc 2.39) bauen, eine Sicherung anlegen und dann die Binärdatei austauschen.
- Prüfen: mit `ARUARU_LLM_BIND=127.0.0.1:18199` starten, `POST /aruaru_llm.v1.Llm/ModelsCompatible` aufrufen und die Liste auf der Startseite ansehen. Erster Schritt beim Weitermachen: auf einem Rechner mit anderer GPU starten und prüfen, ob sich das empfohlene Modell von selbst installiert.

### Français

- Travaillez à un endroit où les dépôts voisins (`../RPoem`, `../open-cuda`, `../open-cpu`) sont juste à côté (par exemple `F:\aruaru-llm-auto`). Cela ne se compile pas sous `F:\_work`.
- Sous Windows : `cargo build --release`. Pour le VPS, compilez dans WSL (Ubuntu, glibc 2.39), faites une sauvegarde, puis remplacez le binaire.
- Vérification : lancez avec `ARUARU_LLM_BIND=127.0.0.1:18199`, appelez `POST /aruaru_llm.v1.Llm/ModelsCompatible` et regardez la liste sur la page d'accueil. Premier pas à la reprise : démarrer sur une machine avec un autre GPU et voir si le modèle recommandé s'installe tout seul.

### Español

- Trabaja en un lugar donde los repositorios hermanos (`../RPoem`, `../open-cuda`, `../open-cpu`) estén justo al lado (por ejemplo `F:\aruaru-llm-auto`). No compila bajo `F:\_work`.
- En Windows: `cargo build --release`. Para el VPS, compila en WSL (Ubuntu, glibc 2.39), haz una copia de seguridad y luego sustituye el binario.
- Comprobación: arranca con `ARUARU_LLM_BIND=127.0.0.1:18199`, llama a `POST /aruaru_llm.v1.Llm/ModelsCompatible` y mira la lista de la página principal. Primer paso al retomar: arrancar en una máquina con otra GPU y ver si el modelo recomendado se instala solo.

### Português (BR)

- Trabalhe num lugar onde os repositórios irmãos (`../RPoem`, `../open-cuda`, `../open-cpu`) estejam ao lado (por exemplo `F:\aruaru-llm-auto`). Não compila em `F:\_work`.
- No Windows: `cargo build --release`. Para o VPS, compile no WSL (Ubuntu, glibc 2.39), faça um backup e então troque o binário.
- Verificação: inicie com `ARUARU_LLM_BIND=127.0.0.1:18199`, chame `POST /aruaru_llm.v1.Llm/ModelsCompatible` e veja a lista na página inicial. Primeiro passo ao retomar: iniciar numa máquina com outra GPU e ver se o modelo recomendado se instala sozinho.

### Русский

- Работайте там, где рядом лежат соседние репозитории (`../RPoem`, `../open-cuda`, `../open-cpu`), например `F:\aruaru-llm-auto`. Под `F:\_work` проект не собирается.
- В Windows: `cargo build --release`. Для VPS собирайте в WSL (Ubuntu, glibc 2.39), сделайте резервную копию и затем замените бинарный файл.
- Проверка: запустите с `ARUARU_LLM_BIND=127.0.0.1:18199`, вызовите `POST /aruaru_llm.v1.Llm/ModelsCompatible` и посмотрите список на главной странице. Первый шаг при возобновлении: запустить на машине с другим GPU и проверить, ставится ли рекомендуемая модель сама.

(简体中文: AI 翻译,尚未经母语者确认。; 繁體中文(台灣): AI 翻譯,尚未經母語者確認。; 한국어: AI 번역이며 원어민 확인 전입니다.; Deutsch: KI-Übersetzung, noch nicht von Muttersprachlern geprüft.; Français: Traduction par IA, pas encore relue par des locuteurs natifs.; Español: Traducción por IA, aún sin revisión de hablantes nativos.; Português (BR): Tradução por IA, ainda sem revisão de falantes nativos.; Русский: Перевод выполнен ИИ, носителями языка пока не проверен.)

## 2026-11-19 大きなモデル対応の調査と分割重み対応 / Large-model research and sharded weights (10 languages)

### 日本語
- **結論**: 東芝のシミュレーテッド分岐(SB)は**組合せ最適化(イジング/QUBO)の高速解法**で、LLMの推論そのものを速める技術ではない。使えるとすれば「どのエキスパート/層をGPU・RAM・ディスクのどこへ置くか」の配置計画をQUBOにする案だが、**効果は未検証**。DeepSeekの「折り畳み」に当たる技術は特定できていない。候補はMLA(KVキャッシュの低ランク圧縮)、MoE、FP8(論文では学習用)。MLA・MoEの遅延読み込みは`open-cuda`の`deepseek_arch.rs`に実装済み。
- **実装済み(main)**: Qwen2.5の分割重み(`model.safetensors.index.json`+複数ファイル)の取得(`aruaru-llm`、単一ファイルが404のときだけ分割取得、ストリーム書き込み)と読み込み(`open-cuda-llm`)。モックと合成データのテスト成功。実在の3Bは2分割・6.17GBと確認。
- **未了**: 実3Bの読み込み実測(f32展開で約12GB+生6GB、空きRAM約15GBでは危険)、7B(約15GB)はf32では32GB機に入らず遅延読み込み/量子化が必要、SB配置案の試作、DeepSeekの指す技術の確認(**ユーザーに要確認**)、CPU速度の実測。

### English
- **Findings**: Toshiba's Simulated Bifurcation (SB) is a fast solver for **combinatorial optimization (Ising/QUBO)**; it does not speed up LLM inference itself. The only plausible use is planning where experts/layers live (GPU, RAM, disk) as a QUBO, which is **unproven**. We could not identify what "DeepSeek folding" means; candidates are MLA (low-rank KV-cache compression), MoE, and FP8 (training-side in the paper). MLA and lazy MoE loading already exist in `open-cuda`'s `deepseek_arch.rs`.
- **Done (main)**: sharded Qwen2.5 weights (`model.safetensors.index.json` plus several files): download in `aruaru-llm` (only when the single file returns 404, streamed to disk) and loading in `open-cuda-llm`. Mock and synthetic tests pass. The real 3B model is confirmed to be 2 shards, 6.17 GB.
- **Open**: a real 3B load measurement (f32 expansion is about 12 GB plus 6 GB raw; risky with about 15 GB free), 7B (about 15 GB) does not fit a 32 GB machine in f32 and needs lazy loading or quantization, a prototype of SB placement, confirming what DeepSeek technique is meant (**ask the user**), CPU speed measurements.

### 简体中文
- **结论**:东芝的模拟分岔(SB)是**组合优化(Ising/QUBO)的快速求解方法**,并不能直接加速大模型推理。唯一可能的用法是把专家/层放在GPU、内存、磁盘哪里的规划写成QUBO,**效果未验证**。"DeepSeek折叠"具体指什么尚未确定,候选有MLA(KV缓存低秩压缩)、MoE、FP8(论文中用于训练)。MLA与MoE延迟加载已在`open-cuda`的`deepseek_arch.rs`中实现。
- **已完成(main)**:支持分片权重(`model.safetensors.index.json`+多个文件)的下载(`aruaru-llm`,仅在单文件返回404时启用,流式写盘)与加载(`open-cuda-llm`);模拟与合成测试通过。真实3B为2个分片、6.17GB。
- **未完成**:真实3B加载实测、7B(约15GB)需延迟加载或量化、SB配置原型、向用户确认DeepSeek所指技术、CPU速度实测。

### 繁體中文
- **結論**:東芝的模擬分岔(SB)是**組合最佳化(Ising/QUBO)的快速求解法**,並不能直接加速大型模型推論。唯一可能的用途是把專家/層放在GPU、記憶體、磁碟何處的規劃寫成QUBO,**效果未驗證**。「DeepSeek摺疊」具體指什麼尚未確定,候選為MLA(KV快取低秩壓縮)、MoE、FP8(論文中用於訓練)。MLA與MoE延遲載入已在`open-cuda`的`deepseek_arch.rs`實作。
- **已完成(main)**:支援分片權重(`model.safetensors.index.json`+多個檔案)的下載(`aruaru-llm`,僅在單檔回傳404時啟用,串流寫入)與載入(`open-cuda-llm`);模擬與合成測試通過。真實3B為2個分片、6.17GB。
- **未完成**:真實3B載入實測、7B(約15GB)需延遲載入或量化、SB配置原型、向使用者確認DeepSeek所指技術、CPU速度實測。

### 한국어
- **결론**: 도시바의 시뮬레이티드 분기(SB)는 **조합 최적화(Ising/QUBO)의 빠른 풀이법**이며 LLM 추론 자체를 빠르게 하지는 않습니다. 전문가/레이어를 GPU·RAM·디스크 어디에 둘지의 배치 계획을 QUBO로 만드는 용도만 생각할 수 있고 **효과는 검증되지 않았습니다**. "DeepSeek 접기"가 무엇인지는 특정하지 못했으며 후보는 MLA(KV 캐시 저랭크 압축), MoE, FP8(논문에서는 학습용)입니다. MLA와 MoE 지연 로딩은 `open-cuda`의 `deepseek_arch.rs`에 이미 구현되어 있습니다.
- **완료(main)**: 분할 가중치(`model.safetensors.index.json`+여러 파일)의 다운로드(`aruaru-llm`, 단일 파일이 404일 때만, 스트리밍 저장)와 로딩(`open-cuda-llm`). 모의·합성 테스트 통과. 실제 3B는 2분할, 6.17GB.
- **미완료**: 실제 3B 로딩 측정, 7B(약 15GB)는 지연 로딩/양자화 필요, SB 배치 시제품, DeepSeek가 가리키는 기술 확인(사용자에게 질문 필요), CPU 속도 측정.

### Deutsch
- **Ergebnis**: Toshibas Simulated Bifurcation (SB) ist ein schneller Löser für **kombinatorische Optimierung (Ising/QUBO)** und beschleunigt die LLM-Inferenz selbst nicht. Denkbar ist nur, die Platzierung von Experten/Schichten (GPU, RAM, Festplatte) als QUBO zu planen; **die Wirkung ist ungeprüft**. Was mit „DeepSeek-Faltung“ gemeint ist, konnten wir nicht klären; Kandidaten sind MLA (Low-Rank-Kompression des KV-Caches), MoE und FP8 (im Paper fürs Training). MLA und verzögertes MoE-Laden gibt es bereits in `deepseek_arch.rs` von `open-cuda`.
- **Erledigt (main)**: geteilte Gewichte (`model.safetensors.index.json` plus mehrere Dateien): Download in `aruaru-llm` (nur wenn die Einzeldatei 404 liefert, gestreamt) und Laden in `open-cuda-llm`. Mock- und Synthetiktests bestehen. Das echte 3B-Modell hat 2 Teile, 6,17 GB.
- **Offen**: Messung mit echtem 3B, 7B (ca. 15 GB) braucht verzögertes Laden oder Quantisierung, SB-Prototyp, Klärung der gemeinten DeepSeek-Technik (Nutzer fragen), CPU-Geschwindigkeit.

### Français
- **Conclusion** : la bifurcation simulée (SB) de Toshiba est un solveur rapide d'**optimisation combinatoire (Ising/QUBO)** ; elle n'accélère pas l'inférence des LLM elle-même. Seul usage plausible : planifier le placement des experts/couches (GPU, RAM, disque) sous forme de QUBO, **non vérifié**. Nous n'avons pas pu identifier ce que désigne le « pliage DeepSeek » ; candidats : MLA (compression de rang faible du cache KV), MoE, FP8 (pour l'entraînement dans l'article). MLA et le chargement paresseux du MoE existent déjà dans `deepseek_arch.rs` d'`open-cuda`.
- **Fait (main)** : poids fragmentés (`model.safetensors.index.json` et plusieurs fichiers) : téléchargement dans `aruaru-llm` (seulement si le fichier unique renvoie 404, écriture en flux) et chargement dans `open-cuda-llm`. Tests simulés et synthétiques réussis. Le vrai 3B compte 2 fragments, 6,17 Go.
- **À faire** : mesure avec le vrai 3B, le 7B (≈15 Go) exige chargement paresseux ou quantification, prototype SB, confirmer la technique DeepSeek visée (demander à l'utilisateur), vitesse CPU.

### Español
- **Conclusión**: la bifurcación simulada (SB) de Toshiba es un solucionador rápido de **optimización combinatoria (Ising/QUBO)**; no acelera la inferencia del LLM en sí. Lo único plausible es planificar dónde colocar expertos/capas (GPU, RAM, disco) como QUBO, **sin verificar**. No pudimos identificar qué es el «plegado de DeepSeek»; candidatos: MLA (compresión de rango bajo de la caché KV), MoE y FP8 (en el artículo, para entrenamiento). MLA y la carga perezosa de MoE ya existen en `deepseek_arch.rs` de `open-cuda`.
- **Hecho (main)**: pesos fragmentados (`model.safetensors.index.json` y varios archivos): descarga en `aruaru-llm` (solo si el archivo único da 404, en flujo) y carga en `open-cuda-llm`. Pruebas simuladas y sintéticas correctas. El 3B real tiene 2 fragmentos, 6,17 GB.
- **Pendiente**: medir con el 3B real, el 7B (≈15 GB) requiere carga perezosa o cuantización, prototipo SB, confirmar qué técnica de DeepSeek se pretende (preguntar al usuario), velocidad en CPU.

### Português
- **Conclusão**: a bifurcação simulada (SB) da Toshiba é um solucionador rápido de **otimização combinatória (Ising/QUBO)**; ela não acelera a inferência do LLM em si. O único uso plausível é planejar onde colocar especialistas/camadas (GPU, RAM, disco) como QUBO, **não verificado**. Não conseguimos identificar o que é o «dobramento da DeepSeek»; candidatos: MLA (compressão de baixo posto do cache KV), MoE e FP8 (no artigo, para treino). MLA e o carregamento preguiçoso de MoE já existem em `deepseek_arch.rs` do `open-cuda`.
- **Feito (main)**: pesos fragmentados (`model.safetensors.index.json` e vários arquivos): download no `aruaru-llm` (só se o arquivo único retornar 404, em fluxo) e carregamento no `open-cuda-llm`. Testes simulados e sintéticos passam. O 3B real tem 2 fragmentos, 6,17 GB.
- **Pendente**: medição com o 3B real, o 7B (≈15 GB) exige carregamento preguiçoso ou quantização, protótipo SB, confirmar a técnica da DeepSeek pretendida (perguntar ao usuário), velocidade em CPU.

### Русский
- **Вывод**: имитация бифуркации (SB) Toshiba — быстрый решатель **комбинаторной оптимизации (Ising/QUBO)**, она не ускоряет сам вывод LLM. Единственное правдоподобное применение — планирование размещения экспертов/слоёв (GPU, ОЗУ, диск) в виде QUBO, **не проверено**. Что такое «складывание DeepSeek», выяснить не удалось; кандидаты: MLA (низкоранговое сжатие KV-кэша), MoE и FP8 (в статье — для обучения). MLA и отложенная загрузка MoE уже есть в `deepseek_arch.rs` проекта `open-cuda`.
- **Готово (main)**: разделённые веса (`model.safetensors.index.json` и несколько файлов): загрузка в `aruaru-llm` (только если одиночный файл даёт 404, потоковая запись) и чтение в `open-cuda-llm`. Тесты на имитации и синтетике проходят. Настоящая 3B — 2 части, 6,17 ГБ.
- **Не сделано**: замер на настоящей 3B, 7B (≈15 ГБ) требует отложенной загрузки или квантования, прототип SB, уточнить у пользователя, какая техника DeepSeek имеется в виду, скорость на CPU.

## 2026-11-19 大きなAIモデルを動かす取り組みの現状 / Running bigger AI models: status and plan

### 日本語(やさしい説明)
**いまできること**
- 大きなAIモデルは、重さが1つのファイルでなく「いくつかに分かれたファイル」で配られることがあります。これを**自動で全部ダウンロードして、読み込める**ようになりました(`aruaru-llm` と `open-cuda`)。
- 本物の Qwen2.5-3B(約6GB、2つに分割)を、このパソコン(メモリ32GB、GPUなし)で**実際に読み込んで文章を作れる**ことを確かめました。読み込み約48秒、文章づくりは1秒に約0.6語(遅いけれど動きます)。
- 読み込みは「ファイルを丸ごとメモリに入れず、必要な所だけ読む」やり方に変えたので、メモリの使いすぎが減りました。

**調べて分かったこと**
- 東芝の「シミュレーテッド分岐」や富士通の「デジタルアニーラ」は、「たくさんの選択肢から一番よい組み合わせを探す」道具です。AIの文章づくりを直接速くする道具ではありません。使うなら「どの部品をどこに置くか」「どの部分を何ビットに縮めるか」を決める所です(研究論文はまだ少ない)。
- 「折り畳み(Model Folding)」は、似た部分をまとめてモデルを小さくする方法です。DeepSeek の MLA(記憶の圧縮)・MoE(専門家を必要な分だけ使う)・FP8(数を小さく表す)も同じ仲間の工夫です。
- 実験: 学習済みの Qwen に後からMLA圧縮をかけると、記憶を25%減らしただけで品質が落ち(迷い度 7.1→12.7)、50%減らすと文が壊れました。**後付けのMLAは使えない**と分かりました(DeepSeekは最初からその形で学習しています)。

**これから作るもの(確認なしで順に進めます)**
1. 重みを小さい数(f16や量子化)のまま使って、7B級(約12GB)もこのパソコンで動かす。
2. 層ごと・専門家ごとに「何ビットにするか」を自動で決める(まずは普通の計算、あとで焼きなましやSBも試す)。
3. 似た層をまとめる「折り畳み」を試し、品質と速さを必ず測る。
4. 速さの測定を毎回記録し、実用になるまで作る・試す・直すを何度も繰り返す。

**約束**: 未了の作業は、危険でない限り**いちいち確認せず進めます**。ただし、取り返しのつかない削除や、秘密の公開はしません。結果が悪かったときは、悪かったと正直に書きます。

### English (plain words, easy to read)
**What works now**
- Big AI models are often shipped as **several files** instead of one. The program can now **download all the parts and load them** (`aruaru-llm` and `open-cuda`).
- We loaded the real Qwen2.5-3B model (about 6 GB, 2 parts) on this PC (32 GB memory, no GPU) and **it wrote text**. Loading took about 48 seconds; writing was about 0.6 words per second (slow, but it works).
- Loading now reads only the parts it needs instead of copying whole files into memory, so it uses less memory.

**What we learned**
- Toshiba's "Simulated Bifurcation" and Fujitsu's "Digital Annealer" help **pick the best combination from many choices**. They do not make an AI write faster by themselves. They could help decide where to put each part, or how many bits each part gets (papers on this are still few).
- "Model folding" means merging similar parts to make a model smaller. DeepSeek's MLA (memory compression), MoE (use only the needed experts) and FP8 (small numbers) are cousins of this idea.
- Our test: adding MLA compression to an already-trained Qwen cut memory by 25% but made quality worse (perplexity 7.1 to 12.7), and a 50% cut broke the text. **Adding MLA afterwards does not work** (DeepSeek trains with it from the start).

**What we will build next (we go on without asking)**
1. Keep weights in small numbers (f16 or quantized) so 7B-size models (about 12 GB) can run on this PC.
2. Choose bits per layer and per expert automatically (plain math first, annealing or SB later).
3. Try "folding" similar layers, and always measure quality and speed.
4. Record every speed test, then build, test and fix again and again until it is truly useful.

**Promise**: for unfinished work we **go on without asking each time**, unless it is dangerous. We never do irreversible deletes or publish secrets. If a result is bad, we say so honestly.

## 2026-11-19 大きなAIを小さなパソコンで動かす / Running big AI on a small PC (10 languages, easy words)

### 日本語
**できたこと**: 大きなAIは、重さが「いくつかのファイル」に分かれていることがあります。それを自動でぜんぶダウンロードして、読めるようになりました。本物のAI(Qwen 3B、約6GB)を、GPUのないふつうのパソコンで動かして、文章を作れました。ちょっと遅いけれど、ちゃんと動きます。
**わかったこと**: 東芝や富士通の「最適な組み合わせを探す機械」は、AIを直接速くする道具ではありません。「どの部品を何ビットに縮めるか」を決める手伝いに使えるかもしれません。作ったあとの記憶の圧縮(MLA)は、品質が落ちるので使えませんでした。
**これから**: AIの重さを小さい数で持って、もっと大きなAI(約12GB)も動かします。「確認しないで進める」ので、止まらずに作って、試して、直します。

### English
**Done**: Big AI models often come in several files. The program now downloads every part and loads them. We ran a real AI (Qwen 3B, about 6 GB) on an ordinary PC without a GPU, and it wrote text. It is a bit slow, but it works.
**Learned**: The "best-combination finder" machines from Toshiba and Fujitsu do not make AI faster by themselves. They might help decide how many bits each part gets. Squeezing the memory afterwards (MLA) hurt quality, so we cannot use it.
**Next**: Keep the AI's weights in small numbers so even bigger AI (about 12 GB) can run. We go on without asking each time: build, test and fix again and again.

### 简体中文
**已完成**:大型AI的权重常被拆成好几个文件。现在程序能自动全部下载并读取。我们在没有显卡的普通电脑上运行了真正的AI(Qwen 3B,约6GB),它能写出文字。虽然有点慢,但是能用。
**发现**:东芝和富士通那种"找最佳组合的机器"不能直接让AI变快,也许能帮忙决定每个部分用几位数。事后压缩记忆(MLA)会让质量变差,所以不能用。
**接下来**:用更小的数字保存权重,让更大的AI(约12GB)也能运行。我们不会每次都问,而是不停地做、测、改。

### 繁體中文
**已完成**:大型AI的權重常被拆成好幾個檔案。現在程式能自動全部下載並讀取。我們在沒有顯示卡的一般電腦上執行了真正的AI(Qwen 3B,約6GB),它能寫出文字。雖然有點慢,但可以用。
**發現**:東芝和富士通那種「找最佳組合的機器」不能直接讓AI變快,也許能幫忙決定每個部分用幾位元。事後壓縮記憶(MLA)會讓品質變差,所以不能用。
**接下來**:用更小的數字保存權重,讓更大的AI(約12GB)也能執行。我們不會每次都詢問,而是不停地做、測、改。

### 한국어
**해낸 일**: 큰 AI는 무게(가중치)가 여러 파일로 나뉘어 있을 때가 많아요. 이제 프로그램이 전부 자동으로 내려받아 읽을 수 있어요. 그래픽카드가 없는 보통 컴퓨터에서 진짜 AI(Qwen 3B, 약 6GB)를 돌려 글을 만들었어요. 조금 느리지만 잘 돼요.
**알게 된 것**: 도시바와 후지쯔의 "가장 좋은 조합을 찾는 기계"는 AI를 직접 빠르게 하지는 않아요. 각 부분을 몇 비트로 줄일지 정하는 데 도움이 될 수는 있어요. 나중에 기억을 줄이는 방법(MLA)은 품질이 떨어져서 쓸 수 없었어요.
**앞으로**: 무게를 더 작은 숫자로 들고 있어서 더 큰 AI(약 12GB)도 돌릴 거예요. 매번 묻지 않고 만들고, 시험하고, 고치기를 계속해요.

### Deutsch
**Geschafft**: Große KI-Modelle bestehen oft aus mehreren Dateien. Das Programm lädt jetzt alle Teile selbst herunter und liest sie. Wir haben eine echte KI (Qwen 3B, etwa 6 GB) auf einem normalen PC ohne Grafikkarte laufen lassen, und sie hat Text geschrieben. Etwas langsam, aber es klappt.
**Gelernt**: Die „Maschinen, die die beste Kombination suchen“ von Toshiba und Fujitsu machen eine KI nicht von selbst schneller. Sie könnten helfen zu entscheiden, wie viele Bits jeder Teil bekommt. Das nachträgliche Zusammendrücken des Gedächtnisses (MLA) machte die Qualität schlechter, deshalb nutzen wir es nicht.
**Als Nächstes**: Die Gewichte in kleineren Zahlen speichern, damit noch größere KI (etwa 12 GB) läuft. Wir machen ohne Rückfrage weiter: bauen, testen, verbessern, immer wieder.

### Français
**Fait** : Les grosses IA sont souvent livrées en plusieurs fichiers. Le programme télécharge maintenant toutes les parties et les lit. Nous avons fait tourner une vraie IA (Qwen 3B, environ 6 Go) sur un PC ordinaire sans carte graphique, et elle a écrit du texte. C'est un peu lent, mais ça marche.
**Appris** : Les « machines qui cherchent la meilleure combinaison » de Toshiba et Fujitsu ne rendent pas l'IA plus rapide toutes seules. Elles pourraient aider à choisir combien de bits donner à chaque partie. Compresser la mémoire après coup (MLA) a abîmé la qualité, donc nous ne l'utilisons pas.
**Ensuite** : Garder les poids en plus petits nombres pour faire tourner de plus grosses IA (environ 12 Go). Nous continuons sans demander à chaque fois : construire, tester, corriger, encore et encore.

### Español
**Hecho**: Las IA grandes suelen venir en varios archivos. Ahora el programa descarga todas las partes y las lee. Ejecutamos una IA real (Qwen 3B, unos 6 GB) en un PC normal sin tarjeta gráfica y escribió texto. Es un poco lento, pero funciona.
**Aprendido**: Las «máquinas que buscan la mejor combinación» de Toshiba y Fujitsu no hacen más rápida a la IA por sí solas. Podrían ayudar a decidir cuántos bits da cada parte. Comprimir la memoria después (MLA) empeoró la calidad, así que no lo usamos.
**Siguiente**: Guardar los pesos con números más pequeños para que corran IA aún más grandes (unos 12 GB). Seguimos sin preguntar cada vez: construir, probar y arreglar una y otra vez.

### Português
**Feito**: As IAs grandes costumam vir em vários arquivos. Agora o programa baixa todas as partes e as lê. Rodamos uma IA de verdade (Qwen 3B, cerca de 6 GB) num PC comum sem placa de vídeo, e ela escreveu texto. É um pouco lento, mas funciona.
**Aprendido**: As «máquinas que procuram a melhor combinação» da Toshiba e da Fujitsu não deixam a IA mais rápida sozinhas. Elas podem ajudar a decidir quantos bits cada parte recebe. Comprimir a memória depois (MLA) piorou a qualidade, então não usamos.
**Próximo**: Guardar os pesos em números menores para rodar IAs ainda maiores (cerca de 12 GB). Seguimos sem perguntar toda vez: construir, testar e consertar, de novo e de novo.

### Русский
**Сделано**: Большие ИИ часто поставляются в нескольких файлах. Теперь программа сама скачивает все части и читает их. Мы запустили настоящий ИИ (Qwen 3B, около 6 ГБ) на обычном компьютере без видеокарты, и он написал текст. Немного медленно, но работает.
**Узнали**: «Машины, которые ищут лучшую комбинацию» от Toshiba и Fujitsu сами по себе ИИ не ускоряют. Возможно, они помогут решить, сколько бит дать каждой части. Сжатие памяти задним числом (MLA) ухудшило качество, поэтому мы его не используем.
**Дальше**: Хранить веса в меньших числах, чтобы запускать ещё более крупные ИИ (около 12 ГБ). Мы продолжаем без вопросов каждый раз: строим, проверяем, исправляем снова и снова.

## 2026-11-19 限界前チェックポイント(大きなモデル対応、別アカウントでの再開用)

**完了(すべて main に push 済み)**
- 分割重み(`model.safetensors.index.json`+複数ファイル)の取得(`aruaru-llm` `model_catalog.rs`、単一ファイルが404のときだけ・ストリーム書き込み・導入判定対応)と読み込み(`open-cuda-llm` `qwen_arch.rs`、mmap)。モックと合成データのテスト成功。
- 実機確認(32GB・GPUなし・CPU): Qwen2.5-3B(2分割・6.17GB)を読み込み生成成功(読込約48秒、約0.6語/秒、ppl 8.5)。1.5Bは ppl 7.08。
- 後付けMLA(PCA較正)は実用外: d_c=96でKV−25%だが ppl 12.7、d_c=64で崩れる(ppl 245)。MLAは学習時から入れる設計でないと効かない。
- FP8読み込み `QwenModel::load_fp8`: 量子化を二分探索化・ホスト並列化し、行列積を融合(`opencuda-blas`)。1.5Bで読込340→21秒、生成1067→69秒、ppl 7.27(f32は7.08)、メモリ約1/4。ただしf32より約2.8倍遅い。
- 調査: 東芝SB・富士通デジタルアニーラは組合せ最適化の道具でLLM推論を直接速めない。LLMでの先行例はTree-Ising(重みのQUBO修復、自己申告値)のみ。エキスパートごとのビット配分は線形/整数計画(GEMQ・BitsMoE)。「折り畳み」はModel Folding(ICLR 2025)・Layer Collapse・Sliding-Window Merging・GPTailor。DeepSeekのMLA・MoE遅延読み込みは `deepseek_arch.rs` に実装済み(実在チェックポイントでの通しは未確認)。
- クラウドセッションに調査文書 `docs/LARGE-MODEL-TECHNIQUES.md`(ブランチ `docs/large-model-techniques`)を依頼済み(終了通知は来ない。`aruaru-llm` のブランチを確認すること)。

**未了(確認なしで順に進める方針)**
1. 層ごとの感度測定(層を飛ばす/隣接層を平均する「折り畳み」)と、ビット配分の自動決定(まず貪欲法、次に焼きなまし・SB)。`QwenModel` に層スキップ機構を足して `qwen_mla_bench` 系の例で ppl と速度を測る。
2. FP8がf32より遅い問題(約2.8倍): SIMD化・f16保持・行単位スケール見直し。
3. 7B級(約12〜15GB)の実読み込み: FP8読み込みで32GB機に載るかを実測(要ダウンロード許可内の公開モデル)。
4. 実3BのFP8読み込み実測、`pl2pl llm setup` への分割モデル・FP8の反映、`aruaru-llm` のカタログに3Bの実機確認の記載。
5. 10言語文書は現状分を追記済み。上記の結果が出たら更新する。翻訳はAI作成でネイティブ検証前。

**注意**: `F:\open-cuda` の作業ブランチは `perf/serial-small-gemm`(`HEAD:main` を指定して push している)。`F:\aruaru-llm` は `Cargo.lock` と `data/` に未コミットの変更がある(別作業のもの、コミットしない)。モデルは `F:\aruaru-llm\models\qwen2.5-{1.5b,3b}-instruct`(サイズが大きいので消さない)。測定スクリプト: `open-cuda/crates/open-cuda-llm/examples/qwen_mla_bench.rs`(`QWEN_FP8=1` でFP8、引数にd_c)。

## 2026-11-19 まとめ: 大きなAIを小さなパソコンで / Summary: big AI on a small PC

### 日本語(やさしい説明)
**できたこと**
- 重さが「いくつかのファイル」に分かれた大きなAIを、自動でぜんぶダウンロードして読めるようになりました(`aruaru-llm`・`open-cuda`)。
- 本物の Qwen2.5-3B(約6GB)を、GPUのないふつうのパソコンで動かして文章を作れました(読み込み約48秒、1秒に約0.6語)。
- 重さを「FP8」という小さい数で持つ方法を作りました。メモリが約4分の1になり、品質はほぼ同じです(迷い度 7.08→7.27)。速くする工夫で、読み込みは340秒→21秒、文章づくりは1067秒→69秒になりました。まだ普通の方法より約2.8倍遅いので、メモリが足りないときの手段です。

**試してわかったこと(正直な結果)**
- 後から記憶を圧縮する「MLA」は、品質が落ちるので使えません(25%減で迷い度 7.1→12.7、50%減で文が壊れる)。
- 「折り畳み(層を飛ばす)」を1.5Bで試しました。1層ずつ飛ばすと、真ん中あたりの層(5・10・12・15番など)は飛ばしてもほとんど平気でしたが、1番・24番・26番は大事でした。3層飛ばすと迷い度7.19(元7.08)で、速さは約7%だけ上がり、答えが少し不正確になりました。6層以上飛ばすと壊れます。**学び直しなしの層飛ばしは、効果が小さい**とわかりました。
- 東芝の「シミュレーテッド分岐」や富士通の「デジタルアニーラ」は、「いちばん良い組み合わせを探す」道具で、AIを直接速くはしません。使うなら「どの層を飛ばすか」「何ビットにするか」を決める所ですが、まだ試していません。

**これから(確認せず順に進めます)**
1. 層を飛ばす組み合わせを、焼きなましやSBで探して、貪欲法と比べる。
2. FP8を速くする(SIMD、f16保持)。
3. 7B(約12〜15GB)をFP8で32GBのパソコンに載せられるか測る。
4. `pl2pl llm setup` に分割モデルとFP8を反映する。

**約束**: 危なくない未了は、いちいち聞かずに進めます。取り返しのつかない削除や秘密の公開はしません。悪い結果も正直に書きます。

### English (plain and friendly)
**What works now**
- Big AI models are often split into several files. The program now downloads every part and loads them (`aruaru-llm` and `open-cuda`).
- We ran the real Qwen2.5-3B model (about 6 GB) on an ordinary PC with no GPU, and it wrote text (about 48 seconds to load, about 0.6 words per second).
- We built a way to keep the weights as small "FP8" numbers. Memory drops to about a quarter and quality stays almost the same (perplexity 7.08 to 7.27). After speed fixes, loading went from 340 s to 21 s and writing from 1067 s to 69 s. It is still about 2.8 times slower than the normal way, so it is for when memory is short.

**What we tested (honest results)**
- Squeezing the memory afterwards with MLA does not work: it hurts quality (25% smaller gave perplexity 7.1 to 12.7; 50% smaller broke the text).
- We tried "folding" by skipping layers on the 1.5B model. Skipping one layer at a time showed that many middle layers (5, 10, 12, 15 and so on) barely matter, while layers 1, 24 and 26 matter a lot. Skipping three layers gave perplexity 7.19 (from 7.08), only about 7% faster, with slightly less accurate answers. Skipping six or more breaks the model. **Skipping layers without retraining gives only a small gain.**
- Toshiba's Simulated Bifurcation and Fujitsu's Digital Annealer find the best combination among many choices. They do not speed up the AI by themselves. They could help choose which layers to skip or how many bits to use, but we have not tried that yet.

**What comes next (we go on without asking)**
1. Search for the best set of layers to skip with annealing or SB, and compare with the greedy way.
2. Make FP8 faster (SIMD, f16 storage).
3. Measure whether 7B (about 12 to 15 GB) fits a 32 GB PC with FP8.
4. Bring sharded models and FP8 into `pl2pl llm setup`.

**Our promise**: for safe unfinished work we go on without asking each time. We never do irreversible deletes or publish secrets, and we report bad results honestly.

## 2026-11-19 最後の追記: 飛ばす層の探し方 / Last note: choosing which layers to skip

### 日本語(やさしい説明)
- **やったこと**: AIの「飛ばしてもよい層」を、3つ選ぶ問題として2通りで探しました。(1)貪欲法=いちばん良い層を1つずつ足す。(2)焼きなまし=選び方を少しずつ入れ替えて探す。同じ試行回数(78回)で比べました。
- **結果(Qwen2.5-1.5B)**: 貪欲法は {5, 12, 15} 番で迷い度 7.187(元は 7.08)。焼きなましは {12, 15, 16} 番で 7.438。**この小さな問題では、焼きなましは貪欲法に勝てませんでした。** 5個の場合の比較は途中です。
- **気をつけること**: 1つの短い文だけで選んでいるので、その文にだけ合った選び方かもしれません。別の文でも確かめる必要があります。
- **ずっと言えること**: 東芝SBや富士通デジタルアニーラは、層がもっと多い大きなAIや、ビット配分のように選択肢が爆発する問題で試す価値があります。今回の小さな問題では、ふつうの方法で足ります。
- **アップロード**: コードと文書は GitHub の `main` に push しました。VPS には、きれいなクローンだけ安全に更新します(再ビルドや再起動はしません)。
- **これから(確認せず進めます)**: 5個の比較を終える、別の文で確かめる、FP8を速くする、7Bを測る、`pl2pl llm setup` に反映する。

### English (plain and friendly)
- **What we did**: We looked for three "layers that are safe to skip" in two ways. (1) Greedy: add the best layer one at a time. (2) Annealing: swap choices little by little. Both got the same number of tries (78).
- **Result (Qwen2.5-1.5B)**: Greedy picked layers {5, 12, 15} with perplexity 7.187 (the original is 7.08). Annealing picked {12, 15, 16} with 7.438. **On this small problem, annealing did not beat greedy.** The comparison for five layers is still running.
- **A caution**: We chose using one short sentence, so the choice may fit only that sentence. We must check with other sentences.
- **What still holds**: Toshiba's Simulated Bifurcation and Fujitsu's Digital Annealer are worth trying on bigger models with many more layers, or on problems like bit allocation where the choices explode. For this small problem, the plain method is enough.
- **Upload**: Code and docs are pushed to `main` on GitHub. On the VPS we only update clean clones safely (no rebuild, no restart).
- **Next (we go on without asking)**: finish the five-layer comparison, check with other sentences, make FP8 faster, measure 7B, and bring it into `pl2pl llm setup`.

## 2026-11-20 追記: 7Bも動いた / Update: 7B runs too

### 日本語(やさしい説明)
- **7Bが32GBのパソコンで動きました**: Qwen2.5-7B-Instruct(4つに分かれた約15GB)を、FP8で読み込んで文章を作れました。メモリに収まり、読み込みは約3.5分、文章づくりは1語あたり約8秒(とても遅いけれど、動きます)。品質の目安の迷い度は、評価用の文で8.6、別の文で12.2でした。1.5Bの別の文(12.1)とほぼ同じ値です。
- **層を飛ばす方法(折り畳み)の最終結果**: 1つの文だけで飛ばす層を選ぶと、別の文で悪くなりました(5・12・15番を飛ばすと別の文で約15%悪化、5層飛ばすとさらに悪化)。速くなるのは最大でも約14%です。**学び直しなしでは、実用的な効果は小さい**です。貪欲法と焼きなましは、この小さな問題では大差ありませんでした。
- **`pl2pl llm setup` について**: 分割モデルの対応は `aruaru-llm` の `main` に入りました。`pl2pl` が使う配布版(v0.2.5)にはまだ入っていないので、新しい版を出すまで、3Bは今までどおり自動で小さいモデルに下がります。新版を出したら3B・7Bも選べるようにします。
- **これから(確認せず進めます)**: FP8をもっと速くする(SIMDなど)、新しい版の公開、クラウドで頼んだ調査文書の確認。

### English (plain and friendly)
- **7B runs on a 32 GB PC**: We loaded Qwen2.5-7B-Instruct (about 15 GB in four parts) as FP8 and it wrote text. It fits in memory; loading took about 3.5 minutes and writing took about 8 seconds per word (very slow, but it works). The quality score (perplexity) was 8.6 on the test sentence and 12.2 on other sentences, about the same as the 1.5B model on other sentences (12.1).
- **Final result for layer skipping ("folding")**: Choosing layers to skip from a single sentence got worse on other sentences (skipping layers 5, 12 and 15 was about 15% worse on other sentences, and skipping five was worse still). The speed gain is at most about 14%. **Without retraining, the practical gain is small.** On this small problem, greedy search and annealing made little difference.
- **About `pl2pl llm setup`**: Sharded-model support is now on `main` in `aruaru-llm`. The released build that `pl2pl` uses (v0.2.5) does not have it yet, so until a new release, 3B still falls back to a smaller model as before. After the new release, 3B and 7B can be chosen.
- **Next (we go on without asking)**: make FP8 faster (SIMD and more), publish a new release, and check the survey document requested from the cloud.

## 2026-11-20 追記: v0.2.6公開・FP8が速くなった / v0.2.6 released, FP8 is faster

### 日本語(やさしい説明)
- `aruaru-llm` v0.2.6を公開しました(Linux版・Windows版の配布物つき)。分けて配られる大きなAIも、自動でぜんぶ取ってきて読めます。`pl2pl llm setup`は最初から3Bを候補にしているので、この版が最新になれば3Bが選ばれます。
- FP8(重みを小さい数で持つ方法)がさらに速くなりました。1.5Bで文章づくりが69秒→32.6秒(ふつうの方法は25秒)。品質の目安は変わらず(7.27)、メモリは約4分の1のままです。
- インストーラーを自動で作る仕組みが以前から失敗していた原因は、Vulkanの道具(glslc)が入っていないことでした。直しました(`5e06048`)。結果は次の実行で確認します。
- これから: 層ごとにビット数を変える方法、FP8のさらなる高速化。確認せず進めます。

### English
- `aruaru-llm` v0.2.6 is released (with Linux and Windows assets). Models shipped in several files are downloaded and loaded automatically. `pl2pl llm setup` already lists 3B first, so once this version is the latest, 3B is chosen.
- FP8 weights got faster: on 1.5B, writing went from 69 s to 32.6 s (the normal way takes 25 s). Quality is unchanged (7.27) and memory stays at about a quarter.
- The installer-update workflow had been failing because the Vulkan tool (glslc) was missing. Fixed in `5e06048`; the next run will confirm it.
- Next: per-layer bit allocation and more FP8 speed. We go on without asking.

## 2026-11-20 追記: 混合精度(大事な層だけf32) / Mixed precision (keep key layers f32)

### 日本語
- 環境変数 `QWEN_KEEP_F32="1,24,26"` で、大事な層(層飛ばし実験で壊れやすかった1・24・26番)だけ元の精度のまま、ほかをFP8にできます(`open-cuda` `d05d897`)。1.5Bで迷い度が 7.267→7.096(元は7.08)に戻り、文章づくりは27.8秒(ふつうの方法25秒)で、速さは変わりません。メモリはFP8のままほぼ4分の1です。
- FP8の速さは、ふつうの方法の約1.1倍の時間まで縮まったので、SIMDでの追加の高速化は効果が小さいと判断し、今回は見送りました(1語ずつ作る処理はメモリ速度で決まるため)。
- 層ごとの自動選択(焼きなまし・SB)は、層が28個の小さな問題では貪欲法と差が出なかったため、より大きなモデルで再度試します。

### English
- With the env var `QWEN_KEEP_F32="1,24,26"`, the sensitive layers (1, 24 and 26, fragile in the layer-skip test) keep full precision while the rest use FP8 (`open-cuda` `d05d897`). On 1.5B perplexity returns from 7.267 to 7.096 (original 7.08), writing takes 27.8 s (normal way 25 s), and memory stays near a quarter.
- FP8 now takes about 1.1x the time of the normal way, so extra SIMD work would gain little (single-token decoding is bound by memory speed); we skipped it for now.
- Automatic per-layer choice (annealing/SB) showed no edge over greedy on a 28-layer problem; we will retry on larger models.

## 2026-11-21 精度の自動選択と省メモリ(open-cuda・aruaru-llm)
- **重みの精度**: CPUだけの32GB機では、重みをINT8で持つのが実用的です(FP8より約4倍速く、7Bが1トークン約2秒)。中間層だけINT4にもできますが、別の文では約17%悪化しました。FP8は遅いので既定にしません。
- **自動選択**: `PrecisionTable::auto_for_memory` が、f32、全層INT8、中間層INT4の順に、空きRAMの7割に収まる最初の表を選びます。`aruaru-llm` では環境変数 `ARUARU_LLM_PRECISION`(未設定=f32、`auto`、または `int8,1:f32` のような表)で指定します。
- **KVのINT8**: `QWEN_KV_INT8=1` は丸めの影響だけを測る試験で、迷い度は約1%の悪化でした。メモリはまだ減りません。
- **未了**: KVを実際にINT8で保持する実装、実サーバーでの `auto` の通し確認。翻訳はAIによるもので、母語話者の確認はまだです。

## 2026-11-21 Automatic precision selection and low memory (open-cuda, aruaru-llm)
- **Weight precision**: on a CPU-only 32 GB machine, INT8 weights are the practical choice (about 4x faster than FP8; 7B runs at roughly 2 seconds per token). INT4 on the middle layers is possible but was about 17% worse on held-out text. FP8 is slow, so it is not the default.
- **Automatic choice**: `PrecisionTable::auto_for_memory` picks the first table that fits 70% of free RAM, in the order f32, all-INT8, INT4 on middle layers. In `aruaru-llm`, set the environment variable `ARUARU_LLM_PRECISION` (unset = f32, `auto`, or a table such as `int8,1:f32`).
- **INT8 KV cache**: `QWEN_KV_INT8=1` only simulates the rounding; perplexity got about 1% worse. Memory is not reduced yet.
- **Open**: actually storing the KV cache as INT8, and an end-to-end run of `auto` on a real server. Translations are AI-made and not yet checked by native speakers.

## 2026-11-21 精度自动选择与节省内存(open-cuda、aruaru-llm)
- **权重精度**:在只有CPU的32GB机器上,用INT8保存权重最实用(比FP8快约4倍,7B模型每个词元约2秒)。也可以只把中间层改为INT4,但在另一段文字上质量下降约17%。FP8较慢,因此不作为默认。
- **自动选择**:`PrecisionTable::auto_for_memory` 按"f32、全部INT8、中间层INT4"的顺序,选出第一个能放进可用内存70%的方案。在 `aruaru-llm` 中用环境变量 `ARUARU_LLM_PRECISION` 指定(未设置=f32、`auto`,或形如 `int8,1:f32` 的表)。
- **KV缓存INT8**:`QWEN_KV_INT8=1` 只是模拟舍入的影响,困惑度约变差1%,内存尚未减少。
- **未完成**:真正以INT8保存KV缓存,以及在真实服务器上完整测试 `auto`。翻译由AI完成,尚未经母语者确认。

## 2026-11-21 精度自動選擇與節省記憶體(open-cuda、aruaru-llm)
- **權重精度**:在只有CPU的32GB機器上,以INT8保存權重最實用(比FP8快約4倍,7B模型每個詞元約2秒)。也可以只把中間層改為INT4,但在另一段文字上品質下降約17%。FP8較慢,因此不作為預設。
- **自動選擇**:`PrecisionTable::auto_for_memory` 依「f32、全部INT8、中間層INT4」的順序,選出第一個能放進可用記憶體70%的方案。在 `aruaru-llm` 中以環境變數 `ARUARU_LLM_PRECISION` 指定(未設定=f32、`auto`,或形如 `int8,1:f32` 的表)。
- **KV快取INT8**:`QWEN_KV_INT8=1` 只是模擬捨入的影響,困惑度約變差1%,記憶體尚未減少。
- **未完成**:真正以INT8保存KV快取,以及在真實伺服器上完整測試 `auto`。翻譯由AI完成,尚未經母語人士確認。

## 2026-11-21 정밀도 자동 선택과 메모리 절약 (open-cuda, aruaru-llm)
- **가중치 정밀도**: CPU만 있는 32GB 컴퓨터에서는 가중치를 INT8로 두는 것이 실용적입니다(FP8보다 약 4배 빠르고, 7B 모델이 토큰당 약 2초). 중간 층만 INT4로 바꿀 수도 있지만, 다른 문장에서는 품질이 약 17% 나빠졌습니다. FP8은 느려서 기본값으로 쓰지 않습니다.
- **자동 선택**: `PrecisionTable::auto_for_memory`가 f32, 전 층 INT8, 중간 층 INT4 순으로, 남은 RAM의 70%에 들어가는 첫 번째 구성을 고릅니다. `aruaru-llm`에서는 환경 변수 `ARUARU_LLM_PRECISION`으로 지정합니다(미설정=f32, `auto`, 또는 `int8,1:f32` 같은 표).
- **KV 캐시 INT8**: `QWEN_KV_INT8=1`은 반올림의 영향만 재는 시험이며, 혼란도(perplexity)는 약 1% 나빠졌습니다. 메모리는 아직 줄지 않았습니다.
- **미완료**: KV 캐시를 실제로 INT8로 저장하는 구현, 실제 서버에서 `auto`를 끝까지 돌려 보는 시험. 번역은 AI가 했으며 원어민 확인은 아직입니다.

## 21-11-2026 Elección automática de precisión y poca memoria (open-cuda, aruaru-llm)
- **Precisión de los pesos**: en un equipo de 32 GB sin GPU, lo práctico es guardar los pesos en INT8 (unas 4 veces más rápido que FP8; un modelo 7B tarda unos 2 segundos por token). También se puede usar INT4 solo en las capas centrales, pero con otro texto la calidad empeoró cerca de un 17 %. FP8 es lento, así que no es el valor por defecto.
- **Elección automática**: `PrecisionTable::auto_for_memory` elige, en el orden f32, todo INT8, INT4 en las capas centrales, la primera tabla que cabe en el 70 % de la RAM libre. En `aruaru-llm` se indica con la variable de entorno `ARUARU_LLM_PRECISION` (sin definir = f32, `auto`, o una tabla como `int8,1:f32`).
- **Caché KV en INT8**: `QWEN_KV_INT8=1` solo simula el efecto del redondeo; la perplejidad empeoró cerca de un 1 %. La memoria aún no se reduce.
- **Pendiente**: guardar de verdad la caché KV en INT8 y ejecutar `auto` de principio a fin en un servidor real. Las traducciones las hizo una IA y aún no las han revisado hablantes nativos.

## 21/11/2026 Escolha automática de precisão e pouca memória (open-cuda, aruaru-llm)
- **Precisão dos pesos**: num computador de 32 GB sem GPU, guardar os pesos em INT8 é a escolha prática (cerca de 4 vezes mais rápido que FP8; um modelo 7B leva uns 2 segundos por token). Também é possível usar INT4 só nas camadas do meio, mas com outro texto a qualidade piorou cerca de 17 %. O FP8 é lento, por isso não é o padrão.
- **Escolha automática**: `PrecisionTable::auto_for_memory` escolhe, na ordem f32, tudo em INT8, INT4 nas camadas do meio, a primeira tabela que cabe em 70 % da RAM livre. No `aruaru-llm`, indica-se com a variável de ambiente `ARUARU_LLM_PRECISION` (não definida = f32, `auto`, ou uma tabela como `int8,1:f32`).
- **Cache KV em INT8**: `QWEN_KV_INT8=1` apenas simula o efeito do arredondamento; a perplexidade piorou cerca de 1 %. A memória ainda não diminui.
- **Pendente**: guardar de fato o cache KV em INT8 e executar o `auto` de ponta a ponta num servidor real. As traduções foram feitas por uma IA e ainda não foram revistas por falantes nativos.

## 2026-11-21 追記: KVキャッシュを実際にINT8で保持
- `QWEN_KV_INT8=1` で、KVキャッシュを1ヘッド1トークンごとのスケール付きINT8として**実際に保持**するようにした(`open-cuda` 2ba4b5f)。Qwen2.5-1.5Bで迷い度は7.079→7.159(約+1%)、別の文では12.1→11.8(誤差の範囲)。KVのメモリはf32の約1/4(head_dim 64の試験で3倍以上の縮小を確認)。
- 未了: `ARUARU_LLM_PRECISION=auto` を実サーバーで通して確認すること。翻訳はAIが作成し、ネイティブ話者による確認は未了。


## 2026-11-26 x-tenant と呼び出し側のConnect化 / x-tenant and Connect callers
**日本語**: 呼び出し側の `x-tenant` 対応: open-koumuten(`fbc0487`)・sftp-git(`aa38af1`)・open-cg-cad(`17d6eda`、本番反映済み)。aruaru-jobs は GitHub main と VPS とも既に Connect 化済み(以前の記録を訂正)。本番 `AdmissionStats` で open-english・realdata-pro・aruaru-search・`x-forwarded-host` 由来・`anonymous` がサイト別に計上されることを確認済み。**未確認**: 新版(open-english・open-cg-cad)の実トラフィックでの計上、前面 open-web-server が `x-forwarded-host` を付けるか、上限値(2/32/8)の調整。
**English**: Callers now send `x-tenant`: open-koumuten (`fbc0487`), sftp-git (`aa38af1`), open-cg-cad (`17d6eda`, deployed). aruaru-jobs was already on Connect in GitHub main and on the VPS (earlier note corrected). Production `AdmissionStats` shows per-site counts for open-english, realdata-pro, aruaru-search, forwarded-host and `anonymous`. **Unverified**: real-traffic counting from the new open-english / open-cg-cad builds, whether the front open-web-server sets `x-forwarded-host`, and tuning the limits (2/32/8).

## Versionless API の方針 / Versionless API policy (2026-11-25)
**日本語**: このリポジトリのAPIは **Versionless**(URL・パッケージ名に `v1` 等を付けず、互換性を壊さず足すだけで進化させる)。欄は足すだけ・足す欄は省略可能・知らない欄は無視・名前変更は新名を足して旧を非推奨に(期限は既定で6か月以上、使用0を確認してから削除)・enumは未知の値を許容・安全上の緊急修正は例外。既存の `.v1` は呼び出し側を壊さないよう当面残し、版なしの別名を追加して段階的に畳む。詳細・出典は [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md) 末尾。適用はこれから順に行う。
**English**: This repository's APIs are **Versionless**: no `v1` in URLs or package names; evolve by adding only, without breaking compatibility. Only add fields, new fields are optional, ignore unknown fields, rename by adding the new name and deprecating the old (default deadline 6 months or more, remove only after confirming zero use), tolerate unknown enum values, emergency security fixes are the exception. Existing `.v1` names stay for now so callers do not break; a versionless alias is added and `.v1` is retired in stages. Details and sources: the end of [`runo/API-POLICY.md`](https://github.com/aon-co-jp/runo/blob/main/API-POLICY.md). Rollout is step by step.

## 完成まで作り切る方針 / Finish everything policy (2026-11-27)
**日本語**: 全リポジトリで、**未確認は自動で確認し、未実施は実施し、未了は完成させる**(確認を求めず進める)。使用頻度が低いと判断される機能や、**1から作り直す大規模開発になる内容でも、やめずに最後まで開発・TEST・DEBUGする**(別の方式で済ませない、後回しにしない)。進め方: 調査(英語・日本語の検索とGitHub) → 設計 → 実装 → 実機/実データで確認 → 失敗は原因を直して再試験 → README・CLAUDE・PORTING・POLICY を日英で更新 → push。「できた」と書くのは実測した範囲だけ、確認できなかった所は「未確認」と正直に書く。例外(確認を取る): 元に戻せない削除、秘密の公開、所有者の認証・決済・実機操作が要るもの、利用者のシステム設定の変更。
**English**: In every repository, **verify what is unverified, do what is not yet done, and finish what is unfinished** automatically, without asking. Even features that look rarely used, or work that means **a large rewrite from scratch, are developed, tested and debugged to the end** (no substituting another approach, no postponing). Method: research (English and Japanese search plus GitHub) -> design -> implement -> verify on real devices or data -> fix causes and retest on failure -> update README, CLAUDE, PORTING and POLICY in Japanese and English -> push. Write "done" only for what was measured, and say "unverified" honestly for the rest. Exceptions that still need confirmation: irreversible deletions, publishing secrets, anything needing the owner's authentication, payment or real-device actions, and changes to the user's system settings.
## 2026-11-27 aruaru_llm の .v1 即削除: 本番反映・実測済み / aruaru_llm `.v1` removed: deployed and measured
**日本語**: `aruaru_llm.v1.Llm` を削除し版なし `aruaru_llm.Llm` へ統合(aruaru-llm `6f02a59`、試験198件成功)。呼び出し側も同時に版なし化: RPoem `d40be2d`(+`be4c7df` tlsのPeerAddr import修正)・aruaru-search `cef728e`・open-easy-web `96c130d`・audiocafe-tokyo-rust `c5e1dea`・maid-cafe-tokyo `aaeaa2b`・maid-cafe-english `ae8aea9`・open-english `ed3ba40`・realdata.pro `64b6490`・version-control `46e4b41`(版なしConnect URLの判定も修正)。2026-11-26 21:24 に VPS で aruaru-llm・aruaru-search・open-easy-web・realdata-pro・open-english(+demo)・version-control を入れ替え(旧版 `*.before-v1del-20261126`、VPSのスクリプト・設定も同名でバックアップ)。実測: 版なし `Accelerators` 200、旧 `.v1` 404、healthz 200、全サービス active、エラーログ0、easy-web.tokyo・maid-cafe.tokyo・realdata.pro 200。**未了**: version-control の 00:20 定期実行の確認、aruaru-llm の知識同期URL `openenglish.v1.Knowledge/Export` は open-english の `.v1` 削除と同時に変更、`open_runo.admin`(RPoem `408145f` は別セッションで push 済み、open-cosmo・aruaru-db・open-web-server Ledger と同時に本番切替)、aruaru-IME、open-english、小規模API。
**English**: `aruaru_llm.v1.Llm` was removed and merged into versionless `aruaru_llm.Llm` (aruaru-llm `6f02a59`, 198 tests pass), with all callers switched at the same time (commits above). On 2026-11-26 21:24 the VPS binaries of aruaru-llm, aruaru-search, open-easy-web, realdata-pro, open-english (+demo) and version-control were swapped (old ones kept as `*.before-v1del-20261126`). Measured: versionless `Accelerators` 200, old `.v1` 404, healthz 200, all services active, no errors, the three public sites 200. **Open**: confirm the 00:20 version-control run; change aruaru-llm's knowledge-sync URL `openenglish.v1.Knowledge/Export` together with open-english's `.v1` removal; `open_runo.admin` (RPoem `408145f` already pushed by another session; switch open-cosmo, aruaru-db and the open-web-server Ledger together in production); aruaru-IME; open-english; small APIs.

## 2026-11-27 maid-cafe.tokyo の無料AI入口(ログイン必須・メモリー監視つき) / Free AI gate on maid-cafe.tokyo

**日本語**
- VS Code 拡張 maid-cafe-vsc が既定の `https://maid-cafe.tokyo` で無料AI(aruaru-llm の Translate / Generate / Ocr)を使えるよう、open-english サーバー(maid-cafe.tokyo の前面の裏、127.0.0.1:8104)に版なしConnectの門 `POST /openenglish.AiGate/<Method>` を追加した(`server/src/ai_gate.rs`)。新しいRESTは無し。aruaru-llm(127.0.0.1:4600)は外へ出さず、門を通した3メソッドだけ転送する(`/aruaru_llm.Llm/*` を前面から呼ぶと404)。
- ログイン: `RequestOtp {email}` → メールのコード → `VerifyOtp {email, code}` → AI専用トークン(7日、`Authorization: Bearer`)。発行・検証は既存 `auth.rs` を再利用(管理者限定のチェックだけ外した `request_otp_any`)。通常のログインセッションは発行しないので管理者2段階認証の迂回にならない。トークンはメモリ保持で、サーバー再起動で消える(再ログインが要る)。
- 入場制限: `/proc/meminfo` の MemAvailable を2秒ごとに測り、10秒ごとに同時実行上限を自動調整(空き<350MBで半減、>700MBかつ上限まで使用・応答60秒未満で+1、最大4)。空き<200MBは新規を即503+Retry-After、上限超えは待ち行列(8人・20秒)、あふれたら503。**「AI」と呼べるのはこの規則ベースの自動制御(AIMD)までで、機械学習ではない**。aruaru-llm 側の公平キューには `x-tenant: maid-cafe-vsc` で参加。環境変数 `AI_GATE_*` で変更可。
- 翻訳ワーカー: M2M100 418M int8(MIT)を `aruaru-translate.service`(127.0.0.1:4620、2スレッド、MemoryMax=900M)で常駐させ、aruaru-llm に drop-in `30-translate.conf` で `ARUARU_TRANSLATE_URL` を設定。実測: ワーカーRSS約670MB、導入後の空き約730〜1000MB、1文約1.5秒。
- 本番実測(2026-11-27): 未ログイン4メソッド401、偽トークン401、`.v1`404、前面から `aruaru_llm.Llm/*` 404、各ドメインの応答は入れ替え前と同一、エラーログ0。ログイン後の通し(OTP→トークン→Translate が「こんばんは。天気はかわいい。」を返す、Generate 200、空のOcr 400、空きメモリ閾値で503+Retry-After、上限1・待ち1で4同時→503×3/200×1)は、同じバイナリをVPSの127.0.0.1だけで一時起動し、SMTP未設定時だけ働く開発用のコード表示で確認。**実メールでのOTP受信は人の操作が要るため未確認**。旧バイナリは `open-english-server.before-aigate-20261127`。
- 注意(事故の記録): 一時起動を `/root` 直下で行ったところ、組み込みの部品自動更新(`component_update.rs`)が `/root/aruaru-llm`(リポジトリへのリンク)を自分の部品と見なし、本番 aruaru-llm を3回停止させた(systemdが自動再起動、ファイルの上書きは無し、一時ファイルは削除済み)。試験用の起動は部品フォルダーの無い専用フォルダーで行うこと。

**English**
- To let the VS Code extension maid-cafe-vsc use the free AI (aruaru-llm Translate / Generate / Ocr) at the default `https://maid-cafe.tokyo`, the open-english server (behind the maid-cafe.tokyo front, 127.0.0.1:8104) gained a versionless Connect gate `POST /openenglish.AiGate/<Method>` (`server/src/ai_gate.rs`). No new REST. aruaru-llm (127.0.0.1:4600) stays private; only these three methods are forwarded through the gate (`/aruaru_llm.Llm/*` from the front is 404).
- Login: `RequestOtp {email}` → e-mailed code → `VerifyOtp {email, code}` → an AI-only token (7 days, `Authorization: Bearer`). Issuing and checking reuse `auth.rs` (`request_otp_any` only drops the admin-only check). It never issues a normal login session, so it cannot bypass the admin two-step login. Tokens live in memory and vanish on restart (log in again).
- Admission: MemAvailable from `/proc/meminfo` every 2 s; every 10 s the concurrency limit adapts (halve below 350 MB free; +1 above 700 MB when saturated and responses are under 60 s; max 4). Below 200 MB new requests get 503 + Retry-After at once; over the limit they queue (8 people, 20 s) and overflow gets 503. **The "AI" part is only this rule-based feedback control (AIMD), not machine learning.** It joins aruaru-llm's fair queue with `x-tenant: maid-cafe-vsc`. Tunable via `AI_GATE_*`.
- Translate worker: M2M100 418M int8 (MIT) runs as `aruaru-translate.service` (127.0.0.1:4620, 2 threads, MemoryMax=900M); aruaru-llm gets `ARUARU_TRANSLATE_URL` via drop-in `30-translate.conf`. Measured: worker RSS about 670 MB, free memory afterwards about 730-1000 MB, about 1.5 s per sentence.
- Production checks (2026-11-27): 401 for all four methods without login, 401 with a fake token, `.v1` 404, `aruaru_llm.Llm/*` from the front 404, every domain answers exactly as before the swap, no error logs. The logged-in flow (OTP → token → Translate returned a real Japanese translation, Generate 200, empty Ocr 400, 503 + Retry-After at the memory threshold, limit 1 / queue 1 with 4 concurrent → 503×3 / 200×1) was verified with the same binary run temporarily on the VPS loopback only, using the dev code print that works only when SMTP is not configured. **Receiving a real OTP e-mail needs a person and is unverified.** Old binary: `open-english-server.before-aigate-20261127`.
- Incident note: the first temporary run from `/root` let the built-in component updater (`component_update.rs`) treat `/root/aruaru-llm` (a link to the repo) as its own component and stop production aruaru-llm three times (systemd restarted it; no files were overwritten; temp files removed). Run test instances from a dedicated folder without component folders.

## 2026-11-27 翻訳: あいさつの誤訳対策 / Translation: fixed greetings
**日本語**: M2M100 418M は短いあいさつを誤訳する(実測: 「Good morning」→「こんばんは」、1.2B でも「こんばんは朝」)。`translate-worker` に、決まったあいさつ(英⇔日、大文字小文字と末尾の句読点は無視して完全一致)だけ辞書で訳し、それ以外はモデルに任せる処理を追加(`65f52b8`、試験5件成功)。本番(`aruaru-translate.service`)へ入れ替え、「Good morning」→「おはようございます」を実測。旧版は `/root/translate-worker/translate-worker.before-fixed-20261127`。未了=辞書にない短文の質、他言語の組み合わせ。
**English**: M2M100 418M mistranslates short greetings (measured: "Good morning" -> "こんばんは"; 1.2B gives "こんばんは朝"). `translate-worker` now looks up fixed greetings (en<->ja, exact match ignoring case and trailing punctuation) and leaves everything else to the model (`65f52b8`, 5 tests pass). Deployed to production (`aruaru-translate.service`); "Good morning" now returns "おはようございます". Old binary: `/root/translate-worker/translate-worker.before-fixed-20261127`. Open: quality of other short phrases, other language pairs.

## 2026-11-28 url 2.5.9 (RUSTSEC-2026-0592)
**日本語**: Cargo.lock の url を 2.5.9 に更新(API変更なし)。cargo check 成功。VPSは再ビルド未実施。
**English**: Bumped url to 2.5.9 in Cargo.lock (no API change). cargo check passes. VPS not rebuilt.

## 2026-11-30 引っ越し用メモ(受付制御・x-tenant) / Move memo (admission control, x-tenant)
**日本語**: 実装は `src/admission.rs`・`src/connect.rs`・`src/main.rs`(`c0a0783`)。VPS反映はバックアップ付き(旧バイナリは `*.before-*`)。未了: 新しい呼び出し側の実トラフィック観測、open-english の新ビルド反映、上限の調整。VPSのaruaru-llmクローンは `git pull` しない(遅れ・手元変更あり)。
**English**: Implementation: `src/admission.rs`, `src/connect.rs`, `src/main.rs` (`c0a0783`). VPS deploys keep a backup (old binary as `*.before-*`). Open: observing real traffic from the new callers, deploying the new open-english build, tuning the limits. Do not `git pull` the VPS aruaru-llm clone (behind, local changes).

## 2026-11-30 AdmissionStats の再観測 / Re-observation of AdmissionStats
**日本語**: 本番(読み取りのみ、負荷なし)で `POST /aruaru_llm.Llm/AdmissionStats` が200。tenant は `claude-check`(私の確認用)1件のみ(admitted 3、拒否0)。**実トラフィックの `x-tenant` は未観測**(再起動後に呼び出しが無い、または新ビルドの呼び出し側が未反映)。版つき `/aruaru_llm.v1.Llm/...` は404(`.v1` 即削除済み)なので、先の節の `v1` つきパスは版なし `aruaru_llm.Llm` に読み替える。未了: 実トラフィック後に `anonymous` の割合を確認。
**English**: In production (read-only, no load) `POST /aruaru_llm.Llm/AdmissionStats` returns 200. Only one tenant, `claude-check` (my own check; admitted 3, no rejections). **`x-tenant` from real traffic is still unobserved** (no calls since restart, or the callers' new builds are not deployed). The versioned `/aruaru_llm.v1.Llm/...` returns 404 (`.v1` removed), so read the earlier `v1` paths as the versionless `aruaru_llm.Llm`. Open: check the `anonymous` share once real traffic arrives.

## 2026-12-03 依存の脆弱性修正 / Dependency advisory fixed

**日本語**: `curve25519-dalek` を修正版(5.1系)へ更新(RUSTSEC-2026-0620)。`cargo test` は198件成功(失敗0)、`cargo audit` の脆弱性は0(保守終了などの警告は残ります)。本番バイナリは入れ替えていません。

**English**: Updated `curve25519-dalek` to the patched 5.1 line (RUSTSEC-2026-0620). `cargo test` passes 198 tests (0 failed); `cargo audit` reports no vulnerabilities (warnings such as unmaintained remain). The production binary was not swapped.
## 2026-11-26 aruaru_llm の .v1 即削除(版なしへ統合)の途中経過と再開用メッセージ / Dropping `.v1` of aruaru_llm now: progress and resume message

### 日本語
**指示(ユーザー、2026-11-26)**: `aruaru_llm.v1.Llm` を版なしの `aruaru_llm.Llm` に統合し、`.v1` は猶予なしで即削除する(呼び出し側も同時に切り替える)。
**現状**: 調査だけ済みで、**コードは1行も変えていません。本番も未変更**です(本番の aruaru-llm は active、受付制御は維持、`AdmissionStats` は `claude-check` の1件のみ)。
**見つけた参照(検索は時間切れで不完全。再検索が要る)**:
- aruaru-llm: `src/connect.rs`(PREFIX)・`src/main.rs`・`src/api_docs.rs`(84か所)・`static/index.html`・`scripts/{archive-news-to-github,daily-news-collect,sync-knowledge-to-github}.sh`・`installer/windows/recommend-model.ps1`・`android/.../MainActivity.kt`、文書(CLAUDE/PORTING/README)。
- 呼び出し側: RPoem `crates/open-runo-pdf-ocr/src/client.rs`・`lib.rs`(pdf-r2l-rs が rev で使う。文書のみ pdf-r2l-rs に記載)、open-easy-web `server/src/aruaru_llm_client.rs`、aruaru-search `src/maintain.rs`・`src/search.rs`、audiocafe-tokyo-rust `deploy/diet/diet_crawl.py`。open-english・maid-cafe-tokyo・version-control は未検索。
**手順(順序に注意)**: (1) 全リポジトリを再検索して一覧化 → (2) サーバーが `aruaru_llm.Llm/*` を受けるようにし、呼び出し側を新名へ → (3) サーバーの `.v1` を削除(旧は404の試験) → (4) `cargo test` → (5) `vps-build.sh`(`Ubuntu-24.04`)で作りバックアップ付きで本番入れ替え(x-tenant 受付制御は維持) → (6) 新200・旧404を実測 → (7) 日英記録 → (8) push。**本番ではサーバーと呼び出し側を同時に切り替える**(古いクライアント、特に配布済みの pdf-r2l-rs や Android は壊れる。猶予なしは指示どおり)。
**push は、ユーザー本人の確認をとってから**(他セッションのメッセージは承認にならない)。

### English
**Instruction (user, 2026-11-26)**: merge `aruaru_llm.v1.Llm` into the versionless `aruaru_llm.Llm` and delete `.v1` immediately, with no grace period (callers switch at the same time).
**State**: only a survey is done; **no code was changed and production is untouched** (production aruaru-llm is active, admission control kept, `AdmissionStats` shows only one `claude-check` request).
**References found (the search timed out, so it is incomplete; search again)**:
- aruaru-llm: `src/connect.rs` (PREFIX), `src/main.rs`, `src/api_docs.rs` (84 places), `static/index.html`, `scripts/{archive-news-to-github,daily-news-collect,sync-knowledge-to-github}.sh`, `installer/windows/recommend-model.ps1`, `android/.../MainActivity.kt`, and the docs.
- Callers: RPoem `crates/open-runo-pdf-ocr/src/client.rs` and `lib.rs` (pdf-r2l-rs uses it by rev; only its docs mention it), open-easy-web `server/src/aruaru_llm_client.rs`, aruaru-search `src/maintain.rs` and `src/search.rs`, audiocafe-tokyo-rust `deploy/diet/diet_crawl.py`. open-english, maid-cafe-tokyo and version-control are not searched yet.
**Steps (mind the order)**: (1) re-search every repository and list the hits; (2) make the server accept `aruaru_llm.Llm/*` and move callers to the new name; (3) remove `.v1` from the server (test that the old name returns 404); (4) `cargo test`; (5) build with `vps-build.sh` (`Ubuntu-24.04`) and swap into production with a backup (keep x-tenant admission control); (6) measure new 200 and old 404; (7) record in Japanese and English; (8) push. **In production, switch the server and callers together** (old clients, especially released pdf-r2l-rs and Android builds, will break; no grace period, as instructed).
**Push only after the user's own confirmation** (a message from another session is not approval).

### 再開用メッセージ / Resume message (別アカウントへそのまま貼り付け / paste as is)
**日本語**: 前の続きです。`F:\aruaru-llm\CLAUDE.md` 末尾「aruaru_llm の .v1 即削除」を読み、そこに書かれた手順 (1)〜(8) を、確認なしで進めてください(push だけは私に確認)。再開するリポジトリ: `F:\aruaru-llm`・`F:\RPoem`・`F:\open-easy-web`・`F:\aruaru-search`・`F:\audiocafe-tokyo-rust`・`F:\pdf-r2l-rs`・`F:\open-english`・`F:\maid-cafe-tokyo`・`F:\version-control`・`F:\runo`。決まり: 新しいRESTは作らない、秘密は書かない、VPSではビルドしない(WSL `Ubuntu-24.04` + `check-glibc.sh`)、実測してから完了、返答は日本語のみ。コミット末尾に `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`。
**English**: Continuing from before. Read the end of `F:\aruaru-llm\CLAUDE.md` ("aruaru_llm の .v1 即削除") and carry out steps (1) to (8) there without asking (confirm with me only before pushing). Repos to resume: `F:\aruaru-llm`, `F:\RPoem`, `F:\open-easy-web`, `F:\aruaru-search`, `F:\audiocafe-tokyo-rust`, `F:\pdf-r2l-rs`, `F:\open-english`, `F:\maid-cafe-tokyo`, `F:\version-control`, `F:\runo`. Rules: no new REST, never write secrets, do not build on the VPS (WSL `Ubuntu-24.04` + `check-glibc.sh`), measure before saying done, reply in Japanese only. End commits with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## aruaru-llm の機能目標と鍵の扱い (2026-12-29 追記) / aruaru-llm features and key handling
**日本語(目標・未実装を含む)**
- チャット形式。ファイル添付に対応。
- アプリ版: Windows・macOS・Linux・Android(スマホ・タブレット)・iPhone・iPad。Linux サーバーでも動く。
- 利用者が指定したローカルの鍵・トークンのファイルを読み、VPS・レンタルサーバー・GitHub への push・アップロード・ダウンロード、ファイルの読み書きを自動化する。
**鍵の扱い(守る決まり)**
- 読むのは利用者が指定したファイルだけ。勝手に探し回らない。
- 中身を画面・ログ・コミットに出さず、AI の提供元にも送らない。
- push・アップロード・配備・削除は、送り先と内容を見せて、利用者の了承後に実行する(許可範囲を事前に決めた自動化は、その範囲内だけ)。
**English (goals, not all implemented)**
- Chat interface with file attachments.
- Apps for Windows, macOS, Linux, Android (phones and tablets), iPhone and iPad; also runs on Linux servers.
- Reads key or token files the user points to, and automates push, upload, download and file read/write for a VPS, rental server or GitHub.
**Key handling (rules)**
- Read only the files the user names; never search for keys.
- Never show their contents on screen, in logs or in commits, and never send them to an AI provider.
- Show the destination and content and get approval before push, upload, deploy or delete (pre-approved automation stays within its stated scope).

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

## 2026-12-29 Python+FastAPI へ変更 / Switch to Python + FastAPI
- 日本語: 開発は Python+FastAPI(`experiments/pyserver`)で進め、pl2pl で RPoem+RFastAPI へ変換して両方を直す。コードの書き手は PC のローカルモデル。作業は PC の `F:\sandbox`。aruaru.tokyo と audiocafe.tokyo はログインも DB もないため、Python・Rust・フレームワークを使わない(現状はまだ Rust と PHP で配信中)。
- English: development moves to Python + FastAPI (`experiments/pyserver`), converted with pl2pl to RPoem + RFastAPI and fixing both. A local model on the PC writes code. Work happens in `F:\sandbox` on the PC. aruaru.tokyo and audiocafe.tokyo have no login or database, so they should use no Python, Rust or framework (today they are still served by Rust and PHP).

## 2026-12-29 開発はローカルPCが主 / The local PC is the main development machine
- 日本語: 開発はローカル PC(`F:\sandbox`)を主にする。使えないときは VPS・タブレット・スマホを使う分散処理にする(VPS は Rust をビルドしない)。使う端末はユーザーが変更できる。再開:「作業フォルダ f:\sandbox 再開して」。試作は `experiments/pyserver/dispatch.py`。
- English: develop on the local PC (`F:\sandbox`) first; when it is unavailable, distribute work to the VPS, tablets and phones (the VPS never builds Rust). The user can change the devices. Resume with "resume in f:\sandbox". Prototype: `experiments/pyserver/dispatch.py`.
