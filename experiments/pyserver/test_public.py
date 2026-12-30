from fastapi.testclient import TestClient

import app
import public

client = TestClient(app.app)


def test_free_use_needs_the_pc_and_is_limited(monkeypatch):
    public.reset()
    monkeypatch.setattr(app, "work", app.dispatch.Dispatcher())
    monkeypatch.setenv("ARUARU_WORKER_TOKEN", "x" * 32)
    body = {"mode": "build", "task": "memo app"}
    assert client.post("/aruaru.Public/Ask", json=body).status_code == 503
    worker = {"x-worker-token": "x" * 32}
    beat = {"name": "pc", "device": "pc", "abilities": ["model"]}
    client.post("/aruaru.Work/Take", json=beat, headers=worker)
    job = client.post("/aruaru.Public/Ask", json=body).json()
    assert client.post("/aruaru.Public/Result", json=job).json() == {"state": "waiting"}
    taken = client.post("/aruaru.Work/Take", json=beat, headers=worker).json()["job"]
    assert "memo app" in taken["payload"]["prompt"]
    reply = "=== FILE: index.html ===\n<h1>hi</h1>\n=== END ===\n"
    client.post("/aruaru.Work/Report", json={"name": "pc", "job_id": taken["id"], "ok": True, "result": reply},
                headers=worker)
    assert client.post("/aruaru.Public/Result", json=job).json()["files"] == {"index.html": "<h1>hi</h1>\n"}
    assert client.post("/aruaru.Public/Result", json={**job, "key": "no"}).status_code == 404
    codes = [client.post("/aruaru.Public/Ask", json=body).status_code for _ in range(7)]
    assert codes.count(429) >= 2
