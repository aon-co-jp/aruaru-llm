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


def test_unknown_address_gets_no_mail(monkeypatch):
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "a@example.com")
    sent = []
    auth.request_code("other@example.com", send=lambda address, code: sent.append(code))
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
