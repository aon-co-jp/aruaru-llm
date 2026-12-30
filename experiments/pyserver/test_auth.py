from fastapi.testclient import TestClient

import app
import auth
import dispatch

client = TestClient(app.app)


def reset(monkeypatch):
    auth.pending.clear()
    auth.sessions.clear()
    auth.sent_times.clear()
    monkeypatch.setattr(app, "work", dispatch.Dispatcher())
    monkeypatch.setenv("SMTP_HOST", "x")
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "owner@example.com")


def login(address, clock=1000.0):
    sent = []
    auth.request_code(address, send=lambda a, c: sent.append(c))
    return auth.verify_code(address, sent[0])


def test_anyone_logs_in_for_60_minutes_but_is_not_owner(monkeypatch):
    reset(monkeypatch)
    token = login("guest@example.com")
    assert auth.valid_session(token) and not auth.is_owner(token)
    assert not auth.valid_session(token, now=lambda: auth.time.time() + 3601)
    header = {"authorization": "Bearer " + token}
    assert client.post("/aruaru.Work/SetDevices", json={"order": ["pc"]}, headers=header).status_code == 403
    assert client.post("/aruaru.Public/Ask", json={"mode": "chat", "task": "a"}).status_code == 401
    assert "guest@" not in str(auth.sessions) + str(auth.pending)


def test_full_when_the_pc_memory_is_used_up_or_too_many_users(monkeypatch):
    reset(monkeypatch)
    app.work.heartbeat("pc", "pc", [], {"vram_percent": 95})
    body = {"email": "guest@example.com"}
    assert client.post("/aruaru.Auth/RequestCode", json=body).status_code == 503
    assert client.post("/aruaru.Work/Status", json={}).json()["full"] is True
    app.work.heartbeat("pc", "pc", [], {"vram_percent": 10})
    monkeypatch.setenv("ARUARU_MAX_USERS", "1")
    login("guest@example.com")
    assert client.post("/aruaru.Auth/RequestCode", json={"email": "b@example.com"}).status_code == 503
