import time

import pytest
from fastapi.testclient import TestClient

import app
import auth
import dispatch
import worker

TOKEN = "t" * 32


def test_takes_and_reports_a_light_job(monkeypatch):
    monkeypatch.setenv("ARUARU_WORKER_TOKEN", TOKEN)
    monkeypatch.setattr(app, "work", dispatch.Dispatcher())
    client = TestClient(app.app)
    auth.sessions["w"] = (time.time() + 60, auth.digest("o@example.com"))
    monkeypatch.setenv("ARUARU_ALLOWED_EMAILS", "o@example.com")
    job = client.post("/aruaru.Work/Submit", json={"kind": "light", "payload": {"task": "ping"}},
                      headers={"authorization": "Bearer w"}).json()["job_id"]
    send = lambda url, token, body: client.post(url, json=body, headers={"x-worker-token": token}).json()
    assert worker.once("", TOKEN, "ph", "phone", send)
    assert app.work.jobs[job]["state"] == "done"
    assert app.work.jobs[job]["result"].startswith("pong")
    assert not worker.once("", TOKEN, "ph", "phone", send)


def test_never_runs_payload_and_requires_https():
    ok, text = worker.handle({"kind": "light", "payload": {"task": "syntax", "source": "raise SystemExit(1)"}})
    assert ok and text == "syntax ok"
    assert not worker.handle({"kind": "light", "payload": {"task": "shell"}})[0]
    with pytest.raises(ValueError):
        worker.check_url("http://example.com")
    assert worker.check_url("https://example.com/") == "https://example.com"


def test_llm_and_mining_only_on_an_opted_in_pc():
    calls = []

    class Process:
        def poll(self):
            return None

    miner = worker.Miner("open-mining run -- miner", start=lambda c: calls.append(c) or Process())
    job = {"kind": "mining", "payload": {"task": "start", "command": "evil"}}
    assert miner.handle("status") == (True, "stopped")
    assert worker.handle(job, miner=miner)[0] and calls == [["open-mining", "run", "--", "miner"]]
    assert not worker.handle(job)[0]
    assert not worker.handle({"kind": "llm", "payload": {"prompt": "x"}})[0]
    with pytest.raises(ValueError):
        worker.Miner("sh -c x")
    d = dispatch.Dispatcher()
    d.heartbeat("ph", "phone", ["mining", "model"])
    d.heartbeat("tab", "tablet", ["mining"])
    d.submit("mining", {})
    assert d.take("ph") is None and d.take("tab") is None
