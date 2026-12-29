import json
import pathlib
import tempfile

import pytest

import scaffold


def test_creates_escaped_pwa_and_never_overwrites():
    with tempfile.TemporaryDirectory() as tmp:
        out = pathlib.Path(tmp) / "site"
        scaffold.create(out, "<b>店</b>", "説明")
        assert "&lt;b&gt;店" in (out / "index.html").read_text(encoding="utf-8")
        assert json.loads((out / "manifest.json").read_text(encoding="utf-8"))["display"] == "standalone"
        with pytest.raises(FileExistsError):
            scaffold.create(out, "x")
