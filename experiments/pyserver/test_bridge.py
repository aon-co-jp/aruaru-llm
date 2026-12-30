import time

from fastapi.testclient import TestClient

import app
import auth
import rust_bridge

client = TestClient(app.app)


class Reply:
    status_code = 200

    def json(self):
        return {"text": "from rust"}


def test_listed_methods_only(monkeypatch):
    auth.sessions["s"] = (time.time() + 60, auth.digest("o@example.com"))
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "o@example.com")
    headers = {"authorization": "Bearer s"}
    monkeypatch.setattr(rust_bridge, "call", lambda method, body: Reply())
    assert client.post("/aruaru_llm.Llm/Chat", json={}).status_code == 401
    assert client.post("/aruaru_llm.Llm/Chat", json={}, headers=headers).json() == {"text": "from rust"}
    assert client.post("/aruaru_llm.Llm/ListTenants", json={}, headers=headers).status_code == 404


def test_remote_address_is_refused(monkeypatch):
    auth.sessions["s"] = (time.time() + 60, auth.digest("o@example.com"))
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "o@example.com")
    monkeypatch.setenv("ARUARU_RUST_URL", "http://example.com")
    reply = client.post("/aruaru_llm.Llm/Chat", json={}, headers={"authorization": "Bearer s"})
    assert reply.status_code == 503
