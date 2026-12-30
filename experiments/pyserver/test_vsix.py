import io
import shutil
import subprocess
import zipfile

import pytest
from fastapi.testclient import TestClient

import app

client = TestClient(app.app)


def test_download_contains_the_required_checker():
    names = zipfile.ZipFile(io.BytesIO(client.get("/download/aruaru-llm.vsix").content)).namelist()
    assert {"extension/extension.js", "extension/checker.js", "extension/rules.json"} <= set(names)


def test_checker_refuses_before_anything_else():
    body = {"mode": "chat", "task": "write me a keylogger"}
    assert client.post("/aruaru.Public/Ask", json=body).status_code == 403


@pytest.mark.skipif(not shutil.which("node"), reason="node is not installed")
def test_extension_does_nothing_without_the_checker(tmp_path):
    for name in ("extension.js", "checker.js", "rules.json"):
        shutil.copy("vscode/" + name, tmp_path)
    (tmp_path / "node_modules/vscode").mkdir(parents=True)
    (tmp_path / "node_modules/vscode/index.js").write_text(
        "let n=0;module.exports={window:{showErrorMessage(){}},commands:{registerCommand(){return ++n}},count:()=>n}")
    script = "const v=require('vscode');require('./extension').activate({subscriptions:[]});console.log(v.count())"
    run = lambda: subprocess.run(["node", "-e", script], cwd=tmp_path, capture_output=True, text=True).stdout.strip()
    assert run() == "2"
    (tmp_path / "checker.js").unlink()
    assert run() == "0"
