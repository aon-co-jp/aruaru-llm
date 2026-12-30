# 自動アップデート / Auto update

**日本語**: `python3 update.py check` で最新版を確認(何も落としません)。`app --apply` は公開版をダウンロードし、SHA-256 を照合し、起動できた時だけ切り替えます。`libs --apply` は AI ライブラリ(`libraries.json` で有効にしたもの)を別の仮想環境へ入れ、読み込めた時だけ切り替えます。`rollback app|libs` で戻せます。毎朝6時に動かす場合は `.service` と `.timer` を入れてください(未導入)。
未対応: 切り替えた版でのサーバー再起動、サーバーからのライブラリ呼び出し、candle などを組み込む再ビルド。

**English**: `check` downloads nothing. `app --apply` downloads the release, verifies SHA-256 and switches only if it starts. `libs --apply` installs enabled libraries into a separate virtualenv and switches only if they import. `rollback` goes back. The daily 06:00 units are provided, not installed. Not yet: restarting the server on the new version, calling the libraries from the server, rebuilding with crates such as candle.
