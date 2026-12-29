"""Functions not yet rewritten in Python are passed to the Rust version running on this computer.
まだ Python に書き直していない機能は、同じコンピューターで動く Rust 版へ中継する。
Only listed methods are passed: no settings, tenants, installs or external AI providers."""
import os
from urllib.parse import urlparse

import httpx

METHODS = {"Chat", "Generate", "GenerateQwen", "GenerateDeepseek", "Translate", "Classify", "ClassifyPii",
           "KnowledgeSearch", "Ocr", "Accelerators", "ModelsCatalog", "DeepseekStatus"}


def call(method, body):
    url = os.environ.get("ARUARU_RUST_URL", "").rstrip("/")
    if urlparse(url).hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError("ARUARU_RUST_URL must point to this computer")
    with httpx.Client(timeout=600, trust_env=False) as client:
        return client.post(url + "/aruaru_llm.Llm/" + method, json=body)
