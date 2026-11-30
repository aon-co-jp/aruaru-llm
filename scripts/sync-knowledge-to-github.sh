#!/bin/bash
# aruaru-llmのモデル非依存の知識(knowledge.rs)をGitHubの公開リポジトリ
# aon-co-jp/maid-cafe-tokyo の english/data/knowledge/knowledge.json へ退避する(2026-11-30 に open-english から移動)。
# VPSを作り直しても、aruaru-llmが起動時にこのファイル(raw.githubusercontent.com)から
# 知識を自動で取り込んで復元する(knowledge::sync_from_remote)。
# 公開してよい内容(接客技法の言い換え・出典URL付き)だけを扱う前提。個人情報・会話は入れない。
# 作業用の別cloneを使い、本番の作業ツリー(別の変更が残っている)には触れない。
set -euo pipefail
BASE="${ARUARU_LLM_BASE_URL:-http://127.0.0.1:4600}"
WORK="${KNOWLEDGE_PUSH_DIR:-/root/.cache/maid-cafe-tokyo-knowledge-push}"
REPO="${KNOWLEDGE_REPO:-https://github.com/aon-co-jp/maid-cafe-tokyo.git}"
BRANCH="${KNOWLEDGE_BRANCH:-main}"
KPATH="${KNOWLEDGE_PATH:-english/data/knowledge/knowledge.json}"

[ -d "$WORK/.git" ] || git clone --depth 1 "$REPO" "$WORK" >/dev/null 2>&1
cd "$WORK"
git pull -q --ff-only origin "$BRANCH"
mkdir -p "$(dirname "$KPATH")"
TMP="$(mktemp)"
curl -fsS --max-time 20 -X POST -H 'content-type: application/json' -d '{}' "$BASE/aruaru_llm.Llm/KnowledgeSearch" | jq '.items' > "$TMP"
# 空・壊れた応答では既存を上書きしない(復元元を守る)
[ "$(jq 'length' "$TMP")" -gt 0 ] || { echo "empty knowledge; skip"; rm -f "$TMP"; exit 0; }
mv "$TMP" "$KPATH"
git add -f "$KPATH"
if git diff --cached --quiet; then
  git push -q origin HEAD:"$BRANCH" && echo "no new change (unpushed commits, if any, pushed)"
else
  git -c user.name="aruaru-llm knowledge sync" -c user.email="noreply@aon-co-jp" commit -q -m "data: knowledge snapshot $(date -u +%Y-%m-%dT%H:%MZ)"
  git push -q origin HEAD:"$BRANCH"
  echo pushed
fi
