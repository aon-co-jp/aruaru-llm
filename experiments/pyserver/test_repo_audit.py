import json
import pathlib
import subprocess
import tempfile

import pytest

import repo_audit as ra


def fake(test_code):
    def runner(args, cwd):
        lock = pathlib.Path(cwd) / "Cargo.lock"
        if args[1] == "update":
            lock.write_text("new")
        found = [] if lock.read_text() == "new" else [
            {"advisory": {"id": "X-1"}, "package": {"name": "p", "version": "1.0.0"}}]
        out = json.dumps({"vulnerabilities": {"list": found}})
        return subprocess.CompletedProcess(args, test_code if args[1] == "test" else 0, out, "boom")
    return runner


@pytest.mark.parametrize("test_code,kept,content", [(0, True, "new"), (1, False, "old")])
def test_update_is_kept_only_when_tests_pass(test_code, kept, content):
    with tempfile.TemporaryDirectory() as tmp:
        lock = pathlib.Path(tmp) / "Cargo.lock"
        lock.write_text("old")
        assert ra.fix(lock, fake(test_code))["kept"] is kept
        assert lock.read_text() == content


def test_broken_audit_is_not_reported_clean():
    bad = lambda args, cwd: subprocess.CompletedProcess(args, 1, "", "no db")
    with pytest.raises(RuntimeError):
        ra.audit(pathlib.Path("Cargo.lock"), bad)
