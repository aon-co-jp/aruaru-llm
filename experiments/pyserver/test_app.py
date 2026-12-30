import pytest
from fastapi.testclient import TestClient

import app
import auth
import model

client = TestClient(app.app)


def test_login_then_usage(monkeypatch):
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "a@example.com")
    sent = []
    assert client.post("/aruaru.System/Usage").status_code == 401
    auth.request_code("A@example.com", send=lambda address, code: sent.append(code))
    token = auth.verify_code("a@example.com", sent[0])
    usage = client.post("/aruaru.System/Usage", headers={"authorization": "Bearer " + token})
    assert 0 <= usage.json()["memory_percent"] <= 100


def test_code_is_locked_after_five_wrong_tries(monkeypatch):
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "b@example.com")
    sent = []
    auth.request_code("b@example.com", send=lambda address, code: sent.append(code))
    for _ in range(5):
        assert auth.verify_code("b@example.com", "x") is None
    assert auth.verify_code("b@example.com", sent[0]) is None


def test_invalid_address_gets_no_mail(monkeypatch):
    sent = []
    auth.request_code("not an address\r\nBcc: x@y.z", send=lambda address, code: sent.append(code))
    assert sent == []


def test_model_must_be_local(monkeypatch):
    monkeypatch.setenv("ARUARU_MODEL_URL", "https://api.example.com/v1")
    with pytest.raises(ValueError):
        model.model_url()


def test_worker_needs_a_token(monkeypatch):
    monkeypatch.setenv("ARUARU_WORKER_TOKEN", "t" * 32)
    body = {"name": "pc1", "device": "pc", "abilities": ["python"]}
    assert client.post("/aruaru.Work/Take", json=body).status_code == 401
    assert client.post("/aruaru.Work/Take", json=body, headers={"x-worker-token": "t" * 32}).json() == {"job": None}


def test_chat_keeps_history_and_attaches_text(monkeypatch):
    seen = []
    monkeypatch.setattr(auth, "valid_session", lambda token: token == "t")
    monkeypatch.setattr(auth, "is_owner", lambda token: token == "t")
    monkeypatch.setattr(model, "chat", lambda messages: seen.append(messages) or "ok")
    body = {"messages": [{"role": "user", "content": "hi"}, {"role": "assistant", "content": "yes"},
                         {"role": "user", "content": "read"}], "attachments": [{"name": "a.txt", "text": "DATA"}]}
    assert client.post("/aruaru.Chat/Send", json=body).status_code == 401
    r = client.post("/aruaru.Chat/Send", json=body, headers={"authorization": "Bearer t"})
    assert r.json() == {"reply": "ok"} and "DATA" in seen[0][-1]["content"] and len(seen[0]) == 3
    bad = {"messages": [{"role": "system", "content": "x"}]}
    assert client.post("/aruaru.Chat/Send", json=bad, headers={"authorization": "Bearer t"}).status_code == 400


def test_build_merges_files_and_rejects_unsafe_names(monkeypatch):
    monkeypatch.setattr(auth, "valid_session", lambda token: token == "t")
    monkeypatch.setattr(auth, "is_owner", lambda token: token == "t")
    reply = "done\n=== FILE: index.html ===\n<p>hi</p>\n=== END ===\n"
    monkeypatch.setattr(model, "chat", lambda messages: reply)
    head = {"authorization": "Bearer t"}
    body = {"task": "page", "files": {"a.css": "p{}"}}
    assert client.post("/aruaru.Project/Build", json=body).status_code == 401
    r = client.post("/aruaru.Project/Build", json=body, headers=head).json()
    assert r["files"] == {"a.css": "p{}", "index.html": "<p>hi</p>\n"} and r["changed"] == ["index.html"]
    assert r["note"] == "done" and r["zip"]
    bad = {"task": "x", "files": {"../x": "1"}}
    assert client.post("/aruaru.Project/Build", json=bad, headers=head).status_code == 400
    monkeypatch.setattr(model, "chat", lambda messages: "=== FILE: /etc/x ===\n1\n=== END ===")
    assert client.post("/aruaru.Project/Build", json=body, headers=head).status_code == 503
