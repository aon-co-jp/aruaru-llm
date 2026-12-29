import pathlib
import tempfile

import convert_debug as cd

BROKEN = 'def double(n):\n    raise NotImplementedError("TODO(rust2py): n.map(|x| x * 2)")\n'
TEST = "import m\nassert m.double(2) == 4\n"


def setup(tmp):
    d = pathlib.Path(tmp)
    (d / "m.py").write_text(BROKEN)
    (d / "check.py").write_text(TEST)
    return d


def test_report_counts_and_classifies():
    with tempfile.TemporaryDirectory() as tmp:
        r = cd.report(setup(tmp))
        assert r["total"] == 1 and r["kinds"]["closure/iterator"] == 1 and not r["broken"]


def test_keeps_only_a_passing_fix():
    with tempfile.TemporaryDirectory() as tmp:
        d = setup(tmp)
        wrong = lambda _: "def double(n):\n    return n\n"
        assert not cd.fix(d / "m.py", "", d / "check.py", ask=wrong)
        assert (d / "m.py").read_text() == BROKEN
        good = lambda _: "```python\ndef double(n):\n    return n * 2\n```"
        assert cd.fix(d / "m.py", "", d / "check.py", ask=good)
        assert "n * 2" in (d / "m.py").read_text()


def test_report_sees_sub_folders_and_comment_todos():
    with tempfile.TemporaryDirectory() as tmp:
        d = pathlib.Path(tmp)
        (d / "sub").mkdir()
        (d / "sub" / "c.py").write_text('A = None  # TODO(rust2py): 定数の式\n'
                                        'def f():\n    raise NotImplementedError("TODO(rust2py): `x` \\"q\\"")\n',
                                        encoding="utf-8")
        r = cd.report(d)
        assert r["total"] == 2 and r["files"] == {"sub/c.py": 2}
        assert r["reasons"]["定数の式"] == 1
