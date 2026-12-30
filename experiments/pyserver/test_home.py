import http.server
import threading

from fastapi.testclient import TestClient

import app


class Old(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("content-type", "text/plain")
        self.end_headers()
        self.wfile.write(("old " + self.path).encode())

    def log_message(self, *args):
        pass


def test_unknown_paths_go_to_previous_site(monkeypatch):
    server = http.server.HTTPServer(("127.0.0.1", 0), Old)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    monkeypatch.setenv("ARUARU_HOME_URL", f"http://127.0.0.1:{server.server_port}")
    client = TestClient(app.app)
    assert client.get("/blog/x?a=1").text == "old /blog/x?a=1"
    assert client.get("/home").text == "old /"
    assert not client.get("/").text.startswith("old ")
    server.shutdown()


def test_no_previous_site_is_404(monkeypatch):
    monkeypatch.delenv("ARUARU_HOME_URL", raising=False)
    assert TestClient(app.app).get("/nothing").status_code == 404


def test_runo_page_may_call_the_single_instance():
    from fastapi.testclient import TestClient
    import app
    client = TestClient(app.app)
    ok = client.post("/aruaru.Work/Status", json={}, headers={"origin": "https://runo.tokyo"})
    assert ok.headers["access-control-allow-origin"] == "https://runo.tokyo"
    other = client.post("/aruaru.Work/Status", json={}, headers={"origin": "https://example.com"})
    assert "access-control-allow-origin" not in other.headers
