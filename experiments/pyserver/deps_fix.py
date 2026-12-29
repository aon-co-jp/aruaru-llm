"""Fix vulnerable Rust dependencies that open-sec reports, and keep only a tested result.
open-sec が知らせた脆弱な依存を直し、試験に通った結果だけを残す。

python deps_fix.py request.json CHECKOUT
request.json: {"repo": "aruaru-db", "lock": "web/Cargo.lock", "packages": ["url", "serde_json"]}
It runs `cargo update`, then `cargo audit` and `cargo test`. On any failure Cargo.lock is restored.
It never commits or pushes.
"""
import json
import pathlib
import re
import subprocess
import sys

PACKAGE = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9_-]{0,63}$")


def run(args, cwd):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=3600)


def check(request: dict, root: pathlib.Path):
    lock = (root / request["lock"]).resolve()
    if lock.name != "Cargo.lock" or root.resolve() not in lock.parents or not lock.is_file():
        raise ValueError("lock must be a Cargo.lock inside the checkout")
    packages = request["packages"]
    if not packages or not all(isinstance(p, str) and PACKAGE.match(p) for p in packages):
        raise ValueError("bad package name")
    return lock, packages


def vulnerable(directory, execute) -> set:
    out = execute(["cargo", "audit", "--json"], directory).stdout
    return {item["package"]["name"] for item in json.loads(out)["vulnerabilities"]["list"]}


def fix(request: dict, root: pathlib.Path, execute=run) -> dict:
    """Running `cargo test` executes the repository's code: use only your own repositories."""
    lock, packages = check(request, root)
    original = lock.read_bytes()
    done = False
    try:
        for name in packages:
            execute(["cargo", "update", "-p", name], lock.parent)
        left = sorted(vulnerable(lock.parent, execute) & set(packages))
        if lock.read_bytes() == original:
            return {"status": "no-change", "left": left}
        if execute(["cargo", "test"], lock.parent).returncode:
            return {"status": "test-failed", "left": left}
        done = True
        return {"status": "partly-fixed" if left else "fixed", "left": left}
    finally:
        if not done:
            lock.write_bytes(original)


if __name__ == "__main__":
    result = fix(json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")), pathlib.Path(sys.argv[2]))
    print(json.dumps(result))
    sys.exit(0 if result["status"] == "fixed" else 1)
