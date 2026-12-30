"""Worker for the PC, phones and tablets (Termux): reports that the device is online and takes light jobs. Standard library only.
スマホ・タブレット(Termux)用の作業プログラム。軽い仕事だけを受け取る。追加インストール不要。

ARUARU_WORKER_TOKEN=... python worker.py https://server --name myphone

Only fixed tasks: nothing received is ever executed. 受け取った内容を実行することはない。
"""
import argparse
import ast
import json
import os
import platform
import time
import urllib.error
import urllib.request
from urllib.parse import urlparse


def check_url(url: str) -> str:
    """The token must not travel in clear text."""
    parts = urlparse(url)
    local = parts.hostname in ("127.0.0.1", "localhost", "::1")
    if not (parts.scheme == "https" or (parts.scheme == "http" and local)) or not parts.hostname:
        raise ValueError("use https (http only for this device)")
    return url.rstrip("/")


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def post(url: str, token: str, body: dict) -> dict:
    request = urllib.request.Request(url, json.dumps(body).encode(),
                                     {"content-type": "application/json", "x-worker-token": token})
    with urllib.request.build_opener(NoRedirect).open(request, timeout=30) as reply:
        return json.loads(reply.read(1_000_000))


def handle(job: dict):
    """(ok, result text)"""
    payload = job.get("payload") or {}
    task = payload.get("task")
    if job.get("kind") != "light":
        return False, "this worker takes light jobs only"
    if task == "ping":
        return True, f"pong: Python {platform.python_version()} {platform.machine()}"
    if task == "syntax":
        try:
            ast.parse(str(payload.get("source", ""))[:200_000])
        except (SyntaxError, ValueError, RecursionError, MemoryError) as exc:
            return False, f"{type(exc).__name__}: {exc}"
        return True, "syntax ok"
    return False, "unknown task"


def once(base: str, token: str, name: str, device: str, send=post) -> bool:
    """Take and finish one job. False when there is nothing to do."""
    job = send(base + "/aruaru.Work/Take", token,
               {"name": name, "device": device, "abilities": []}).get("job")
    if not job:
        return False
    ok, result = handle(job)
    send(base + "/aruaru.Work/Report", token,
         {"name": name, "job_id": job["id"], "ok": ok, "result": result})
    return True


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("server")
    parser.add_argument("--name", default="phone")
    parser.add_argument("--device", choices=("pc", "phone", "tablet"), default="phone")
    args = parser.parse_args()
    token = os.environ.get("ARUARU_WORKER_TOKEN", "")
    if len(token) < 32:
        parser.error("set ARUARU_WORKER_TOKEN (32 characters or more)")
    base = check_url(args.server)
    print("waiting for jobs (Ctrl+C to stop)")
    while True:
        try:
            if once(base, token, args.name, args.device):
                continue
        except (urllib.error.URLError, OSError, ValueError) as exc:
            print(f"server not reachable: {exc}")
        time.sleep(30)


if __name__ == "__main__":
    main()
