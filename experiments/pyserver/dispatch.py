"""Distribute jobs over devices: PC first, then phone, tablet, cloud (vps). The user can change the order.
分散処理: PC を優先し、次にスマホ、タブレット、クラウド(vps)。重い処理はスマホに回さない。順番はユーザーが変更できる。
Workers pull jobs (no inbound access to them is needed). Only fixed job kinds, never shell commands.
State is kept in memory; a restart forgets the queue."""
import functools
import itertools
import threading
import time

DEVICES = ("pc", "phone", "tablet", "vps")
KINDS = {"code": {"model"}, "test": {"python"}, "autodebug": {"python", "git"},
         "rust-build": {"rust"}, "light": set(),
         "llm": {"model"}, "mining": {"mining"}}
ALIVE = 90
LEASE = 1800


def locked(method):
    """Requests run on several threads at once. / 要求は複数のスレッドで同時に動く。"""
    @functools.wraps(method)
    def run(self, *args, **kwargs):
        with self.lock:
            return method(self, *args, **kwargs)
    return run


class Dispatcher:
    def __init__(self, now=time.time):
        self.now = now
        self.lock = threading.RLock()
        self.order = list(DEVICES)
        self.workers = {}
        self.jobs = {}
        self.ids = itertools.count(1)

    @locked
    def heartbeat(self, name, device, abilities, load=None):
        if device not in DEVICES:
            raise ValueError("unknown device")
        abilities = set(abilities)
        if device == "vps":
            abilities.discard("rust")  # policy: never build Rust on the VPS
        if device == "phone":
            abilities.clear()  # policy: heavy work goes to the PC; phones take only "light" jobs
        if device != "pc":
            abilities.discard("mining")  # mining only on the owner's own PC
        self.workers[name] = {"device": device, "abilities": abilities, "seen": self.now(), "load": dict(load or {})}

    @locked
    def full(self, limit=90):
        """Every online PC is short of system memory or VRAM."""
        pcs = [w["load"] for w in self.workers.values() if w["device"] == "pc" and self._alive(w)]
        return bool(pcs) and all(max(p.get("memory_percent", 0), p.get("vram_percent", 0)) >= limit for p in pcs)

    @locked
    def prefer(self, order):
        """The user chooses which devices to use and in which order."""
        if not order or len(set(order)) != len(order) or not set(order) <= set(DEVICES):
            raise ValueError("order must list devices without duplicates")
        self.order = list(order)

    @locked
    def submit(self, kind, payload):
        if kind not in KINDS:
            raise ValueError("unknown job kind")
        job_id = next(self.ids)
        self.jobs[job_id] = {"id": job_id, "kind": kind, "payload": payload, "state": "waiting",
                             "worker": None, "taken": 0, "result": None}
        return job_id

    def _alive(self, worker):
        return self.now() - worker["seen"] <= ALIVE

    def _best(self, kind):
        busy = {j["worker"] for j in self.jobs.values() if j["state"] == "running"}  # spread jobs at the same time
        able = [(self.order.index(w["device"]), name) for name, w in self.workers.items()
                if w["device"] in self.order and name not in busy and self._alive(w) and KINDS[kind] <= w["abilities"]]
        return min(able)[0] if able else None

    @locked
    def can(self, kind):
        """An online device in use is able to do this kind of job (even if busy now)."""
        return any(w["device"] in self.order and self._alive(w) and KINDS[kind] <= w["abilities"]
                   for w in self.workers.values())

    @locked
    def status(self):
        """Which devices are powered on and online (heard from recently), and which one to use first."""
        online = {d: any(w["device"] == d and self._alive(w) for w in self.workers.values()) for d in DEVICES}
        return {"online": online, "use": next((d for d in self.order if online[d]), None), "order": self.order}

    @locked
    def take(self, name):
        """The job for this worker, or None while a better device is able to do it."""
        worker = self.workers.get(name)
        if worker is None or worker["device"] not in self.order:
            return None
        rank = self.order.index(worker["device"])
        if any(j["state"] == "running" and j["worker"] == name and self.now() - j["taken"] <= LEASE
               for j in self.jobs.values()):
            return None  # one job at a time per worker
        for job in self.jobs.values():
            if job["state"] == "running":
                holder = self.workers.get(job["worker"])
                if holder is None or not self._alive(holder) or self.now() - job["taken"] > LEASE:
                    job.update(state="waiting", worker=None)
            if job["state"] == "waiting" and KINDS[job["kind"]] <= worker["abilities"] and self._best(job["kind"]) == rank:
                job.update(state="running", worker=name, taken=self.now())
                return dict(job)
        return None

    @locked
    def report(self, name, job_id, ok, result):
        job = self.jobs.get(job_id)
        if job is None or job["state"] != "running" or job["worker"] != name:
            return False
        job.update(state="done" if ok else "failed", result=result)
        return True
