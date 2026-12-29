#!/bin/sh
# 毎朝: 新しい版があれば試験してから切り替え、失敗したら戻す。版は3つまで残す。
# Daily: test a new version before switching; roll back on failure; keep 3 releases.
set -eu
BASE=/opt/aruaru-llm-py
cd "$BASE/repo"
git fetch -q --depth 1 origin main
new=$(git rev-parse FETCH_HEAD)
old=$(readlink "$BASE/current" 2>/dev/null || true)
[ "$old" = "$BASE/releases/$new" ] && exit 0
rel="$BASE/releases/$new"
mkdir -p "$rel"
git archive "$new" experiments/pyserver | tar -x -C "$rel" --strip-components=2
chmod -R a+rX "$rel"
"$BASE/venv/bin/pip" install -q -r "$rel/requirements.txt"
(cd "$rel" && runuser -u nobody -- env PYTHONDONTWRITEBYTECODE=1 "$BASE/venv/bin/python" -m pytest -q -p no:cacheprovider)
ln -sfn "$rel" "$BASE/current"
systemctl restart aruaru-llm-py
sleep 5
if ! curl -fsS -o /dev/null -m 10 http://127.0.0.1:8190/; then
    [ -n "$old" ] && ln -sfn "$old" "$BASE/current" && systemctl restart aruaru-llm-py
    echo "update failed, rolled back" >&2
    exit 1
fi
ls -1dt "$BASE"/releases/* | tail -n +4 | while read -r dir; do
    [ "$dir" = "$(readlink "$BASE/current")" ] || find "$dir" -delete
done
