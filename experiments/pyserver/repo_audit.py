"""Audit Rust repositories with cargo audit and keep a dependency update only when tests pass.
cargo audit で Rust のリポジトリを監査し、試験に通った依存の更新だけを残す。

report: python repo_audit.py REPO_DIR...
fix:    python repo_audit.py --fix REPO_DIR...

It never commits or pushes. `--fix` runs the repository's own code (cargo test), so use it
only on repositories you trust. commit と push はしない。
"""
import argparse
import json
import pathlib
import subprocess
import sys


def run(args, cwd, timeout=1800):
    return subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=timeout)


def locks(repo: pathlib.Path) -> list:
    return sorted(p for p in repo.rglob("Cargo.lock") if "target" not in p.relative_to(repo).parts)


def audit(lock: pathlib.Path, runner=run) -> list:
    """[(advisory, package, version)]. Raises if the audit itself failed (never "clean" by mistake)."""
    out = runner(["cargo", "audit", "--json", "-f", lock.name], lock.parent)
    try:
        found = json.loads(out.stdout)["vulnerabilities"]["list"]
    except (ValueError, KeyError) as exc:
        raise RuntimeError(f"cargo audit failed in {lock.parent}: {out.stderr[-500:]}") from exc
    return [(v["advisory"]["id"], v["package"]["name"], v["package"]["version"]) for v in found]


def fix(lock: pathlib.Path, runner=run) -> dict:
    before = audit(lock, runner)
    if not before:
        return {"before": [], "after": [], "kept": False, "reason": "clean"}
    original = lock.read_bytes()
    kept = False
    try:
        for name, version in sorted({(n, v) for _, n, v in before}):
            runner(["cargo", "update", "-p", f"{name}@{version}"], lock.parent)
        after = audit(lock, runner)
        if len(after) >= len(before):
            return {"before": before, "after": before, "kept": False, "reason": "no compatible fix"}
        test = runner(["cargo", "test"], lock.parent)
        if test.returncode:
            return {"before": before, "after": before, "kept": False,
                    "reason": "tests failed: " + test.stderr[-1500:]}
        kept = True
        return {"before": before, "after": after, "kept": True, "reason": "tests passed"}
    finally:
        if not kept:
            lock.write_bytes(original)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("repos", nargs="+", type=pathlib.Path)
    parser.add_argument("--fix", action="store_true")
    args = parser.parse_args()
    failed = False
    for repo in args.repos:
        for lock in locks(repo):
            try:
                result = fix(lock) if args.fix else {"before": audit(lock)}
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
                failed = True
                print(f"{lock}: ERROR {exc}")
                continue
            print(f"{lock}: {len(result['before'])} found"
                  + (f", {len(result['after'])} left ({result['reason']})" if args.fix else ""))
            for ident, name, version in result.get("after", result["before"]):
                print(f"    {ident} {name} {version}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
