import json
import pathlib
import tempfile
import types

import pytest

import deps_fix


def fake(test_code, remaining=()):
    def execute(args, cwd):
        if args[1] == "update":
            (cwd / "Cargo.lock").write_text("new")
        out = json.dumps({"vulnerabilities": {"list": [{"package": {"name": n}} for n in remaining]}})
        return types.SimpleNamespace(returncode=test_code if args[1] == "test" else 0, stdout=out)
    return execute


@pytest.mark.parametrize("code,remaining,status,content",
                         [(0, (), "fixed", "new"), (0, ("url",), "partly-fixed", "new"), (1, (), "test-failed", "old")])
def test_keeps_only_tested_updates(code, remaining, status, content):
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / "Cargo.lock").write_text("old")
        request = {"lock": "Cargo.lock", "packages": ["url"]}
        assert deps_fix.fix(request, root, fake(code, remaining))["status"] == status
        assert (root / "Cargo.lock").read_text() == content


def test_rejects_paths_and_options():
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        (root / "Cargo.lock").write_text("old")
        for request in ({"lock": "../Cargo.lock", "packages": ["url"]},
                        {"lock": "Cargo.lock", "packages": ["--config"]}):
            with pytest.raises(ValueError):
                deps_fix.fix(request, root)
