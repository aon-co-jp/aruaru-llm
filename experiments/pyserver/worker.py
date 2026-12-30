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
import shlex
import signal
import subprocess
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import urlparse

import knowledge
from consent import Consent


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


def ask_model(prompt: str) -> str:
    """Only a model server on this computer (OpenAI compatible). / この PC のモデルだけ。"""
    url = os.environ.get("ARUARU_MODEL_URL", "http://127.0.0.1:11434/v1").rstrip("/")
    if urlparse(url).hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError("ARUARU_MODEL_URL must point to this computer")
    body = {"model": os.environ.get("ARUARU_MODEL", "qwen2.5-coder:7b"),
            "messages": [{"role": "user", "content": prompt}]}
    request = urllib.request.Request(url + "/chat/completions", json.dumps(body).encode(),
                                     {"content-type": "application/json"})
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)
    with opener.open(request, timeout=600) as reply:
        return str(json.loads(reply.read(1_000_000))["choices"][0]["message"]["content"])


def pc_load() -> dict:
    """System memory and VRAM usage in percent (what can be read). / メモリと VRAM の使用率。"""
    load = {}
    try:
        if os.name == "nt":
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [("length", ctypes.c_ulong), ("used", ctypes.c_ulong)] + [
                    (n, ctypes.c_ulonglong) for n in ("a", "b", "c", "d", "e", "f", "g")]

            status = Status(length=ctypes.sizeof(Status))
            if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
                load["memory_percent"] = float(status.used)
        else:
            info = dict(line.split(":") for line in Path("/proc/meminfo").read_text().splitlines())
            total, free = (int(info[k].split()[0]) for k in ("MemTotal", "MemAvailable"))
            load["memory_percent"] = 100 - free * 100 / total
        out = subprocess.run(["nvidia-smi", "--query-gpu=memory.used,memory.total", "--format=csv,noheader,nounits"],
                             capture_output=True, text=True, timeout=5)
        used = [float(a) * 100 / float(b) for a, b in (row.split(",") for row in out.stdout.split("\n") if row)]
        if used:
            load["vram_percent"] = min(used)
    except (OSError, ValueError, KeyError, ZeroDivisionError, subprocess.SubprocessError):
        pass
    return load


def model_ready() -> bool:
    url = os.environ.get("ARUARU_MODEL_URL", "http://127.0.0.1:11434/v1").rstrip("/")
    if urlparse(url).hostname not in ("127.0.0.1", "localhost", "::1"):
        return False
    try:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)
        with opener.open(url + "/models", timeout=5):
            return True
    except OSError:
        return False


class Miner:
    """Starts and stops the command the owner typed on this PC. The server can never choose the command.
    持ち主がこの PC で指定した命令だけを開始・停止する(温度と電力は open-mining が見る)。"""

    def __init__(self, command: str = "", start=subprocess.Popen, run=subprocess.run):
        self.command = shlex.split(command, posix=os.name != "nt") if command else []
        if self.command and not Path(self.command[0].strip('"')).stem == "open-mining":
            raise ValueError("the miner command must start with open-mining")
        self.start_process, self.run, self.process = start, run, None

    def running(self) -> bool:
        return self.process is not None and self.process.poll() is None

    def handle(self, action):
        if not self.command:
            return False, "mining is not enabled on this computer"
        if action == "start":
            if not self.running():
                self.process = self.start_process(self.command)
            return True, "mining started"
        if action == "stop":
            self.stop()
            return True, "mining stopped"
        if action == "status":
            return True, "running" if self.running() else "stopped"
        return False, "unknown action"

    def stop(self):
        if self.running():
            if os.name == "nt":
                self.process.terminate()
            else:
                self.process.send_signal(signal.SIGINT)
            try:
                self.process.wait(timeout=30)
            except subprocess.TimeoutExpired:
                self.process.kill()
            self.run([self.command[0].strip('"'), "restore"], timeout=60)


def handle(job: dict, llm=False, miner=None):
    """(ok, result text)"""
    payload = job.get("payload") or {}
    task = payload.get("task")
    kind = job.get("kind")
    if kind == "llm" and llm:
        try:
            prompt = str(payload.get("prompt", ""))[:20_000]
            if os.environ.get("ARUARU_KNOWLEDGE") != "0":
                prompt = knowledge.add(prompt)[:20_000]
            return True, ask_model(prompt)[:100_000]
        except (OSError, ValueError, KeyError, IndexError, TypeError) as exc:
            return False, f"local model server is not available: {type(exc).__name__}"
    if kind == "mining" and miner:
        try:
            return miner.handle(task)
        except (OSError, subprocess.SubprocessError) as exc:
            return False, f"{type(exc).__name__}"
    if kind != "light":
        return False, "this worker does not take this job"
    if task == "ping":
        return True, f"pong: Python {platform.python_version()} {platform.machine()}"
    if task == "syntax":
        try:
            ast.parse(str(payload.get("source", ""))[:200_000])
        except (SyntaxError, ValueError, RecursionError, MemoryError) as exc:
            return False, f"{type(exc).__name__}: {exc}"
        return True, "syntax ok"
    return False, "unknown task"


def once(base: str, token: str, name: str, device: str, send=post, llm=False, miner=None, allowed=lambda: True) -> bool:
    """Take and finish one job. False when there is nothing to do."""
    abilities = (["model"] if llm else []) + (["mining"] if miner and miner.command else [])
    beat = {"name": name, "device": device, "abilities": abilities}
    if device == "pc":
        beat["load"] = pc_load()
    if not allowed():
        return False  # nothing is sent without permission
    job = send(base + "/aruaru.Work/Take", token, beat).get("job")
    if not job:
        return False
    done = []
    work = threading.Thread(target=lambda: done.append(handle(job, llm, miner)), daemon=True)
    work.start()
    work.join(30)
    while work.is_alive():  # keep saying "online" during a long job
        if allowed():
            send(base + "/aruaru.Work/Take", token, beat)
        work.join(30)
    ok, result = done[0] if done else (False, "the job stopped with an error")
    if not allowed():
        return False  # the connection changed and the owner said no
    send(base + "/aruaru.Work/Report", token,
         {"name": name, "job_id": job["id"], "ok": ok, "result": result})
    return True


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("server")
    parser.add_argument("--name", default="phone")
    parser.add_argument("--device", choices=("pc", "phone", "tablet"), default="phone")
    parser.add_argument("--llm", action="store_true", help="PC: answer llm jobs with the local model")
    parser.add_argument("--miner-command", default="", help='PC: e.g. "open-mining run -- <miner> <args>"')
    args = parser.parse_args()
    if args.device != "pc" and (args.llm or args.miner_command):
        parser.error("--llm and --miner-command are for the PC only")
    try:
        miner = Miner(args.miner_command)
    except ValueError as exc:
        parser.error(str(exc))
    token = os.environ.get("ARUARU_WORKER_TOKEN", "")
    if len(token) < 32:
        parser.error("set ARUARU_WORKER_TOKEN (32 characters or more)")
    base = check_url(args.server)
    # phones and tablets ask before using the connection / スマホ・タブレットは通信を使う前に許可を取る
    allowed = (lambda: True) if args.device == "pc" else Consent(base).allowed
    print("waiting for jobs (Ctrl+C to stop)")
    while True:
        try:
            if once(base, token, args.name, args.device, llm=args.llm and model_ready(), miner=miner, allowed=allowed):
                continue
        except (urllib.error.URLError, OSError, ValueError) as exc:
            print(f"server not reachable: {exc}")
        except KeyboardInterrupt:
            miner.stop()
            return
        try:
            time.sleep(30)
        except KeyboardInterrupt:
            miner.stop()
            return


if __name__ == "__main__":
    main()
