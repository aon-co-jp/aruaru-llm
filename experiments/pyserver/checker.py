"""違反チェッカー(言葉の一致による簡易確認。完全な判定ではない)。 / Keyword-based checker; not a complete judgement."""
import json
import re
from pathlib import Path

RULES = json.loads((Path(__file__).parent / "vscode" / "rules.json").read_text(encoding="utf-8"))


def blocked(text):
    return any(re.search(p, text, re.I) for p in RULES["block"])
