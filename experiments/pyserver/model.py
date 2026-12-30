"""コードを書くのはこの PC のモデルサーバーだけ(OpenAI 互換。例: Ollama)。外部には送らない。"""
import os
from urllib.parse import urlparse

import httpx

LOCAL_HOSTS = ("127.0.0.1", "localhost", "::1")


def model_url():
    url = os.environ.get("ARUARU_MODEL_URL", "http://127.0.0.1:11434/v1")
    if urlparse(url).hostname not in LOCAL_HOSTS:
        raise ValueError("ARUARU_MODEL_URL must point to this computer / この PC を指定してください")
    return url.rstrip("/")


def chat(messages):
    """会話(履歴つき)への返事。この PC のモデルだけ。 / Reply to a conversation using the local model only."""
    body = {"model": os.environ.get("ARUARU_MODEL", "qwen2.5-coder:7b"), "messages": messages}
    with httpx.Client(timeout=600, trust_env=False) as client:
        response = client.post(model_url() + "/chat/completions", json=body)
        response.raise_for_status()
        return response.json()["choices"][0]["message"]["content"]


def write_code(task):
    body = {
        "model": os.environ.get("ARUARU_MODEL", "qwen2.5-coder:7b"),
        "messages": [
            {"role": "system", "content": "Write only the code that solves the task."},
            {"role": "user", "content": task},
        ],
    }
    with httpx.Client(timeout=600, trust_env=False) as client:
        response = client.post(model_url() + "/chat/completions", json=body)
        response.raise_for_status()
        return response.json()["choices"][0]["message"]["content"]
