"""Auto-debug for pl2pl rust2py output. / pl2pl の rust2py 出力を自動DEBUGする。

report: python convert_debug.py CONVERTED_DIR
fix:    python convert_debug.py CONVERTED_DIR --fix MODULE --test test_MODULE.py

A fix is kept only when the file parses, has fewer TODOs and the test passes.
直し案は、文法が通り、TODO が減り、テストが通ったときだけ残す。
"""
import argparse
import ast
import collections
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

import model

TODO = re.compile(r'NotImplementedError\("TODO\(rust2py\): (.*)"\)')
KINDS = (
    ("match", r"\bmatch\b|=>"),
    ("async", r"\basync\b|\.await"),
    ("option/result", r"\b(Some|None|Ok|Err)\b|\?;|unwrap"),
    ("closure/iterator", r"\|[^|]*\||\.(iter|map|filter|collect)\("),
    ("struct/impl", r"\b(struct|impl|self)\b|^\w+ \{"),
    ("macro", r"\w+!\("),
    ("path", r"\w+::\w+"),
)


def kind(source: str) -> str:
    return next((name for name, pattern in KINDS if re.search(pattern, source)), "other")


def report(directory: pathlib.Path) -> dict:
    kinds = collections.Counter()
    files = {}
    broken = []
    for path in sorted(directory.glob("*.py")):
        text = path.read_text(encoding="utf-8")
        try:
            ast.parse(text)
        except SyntaxError:
            broken.append(path.name)
        found = TODO.findall(text)
        files[path.name] = len(found)
        kinds.update(kind(line) for line in found)
    return {"files": files, "kinds": kinds, "broken": broken, "total": sum(files.values())}


def extract_code(reply: str) -> str:
    block = re.search(r"```(?:python)?\n(.*?)```", reply, re.S)
    return block.group(1) if block else reply


def passes(module: pathlib.Path, text: str, test: pathlib.Path) -> str:
    """Run the test against a candidate in a temporary copy. Returns "" on success."""
    with tempfile.TemporaryDirectory() as tmp:
        work = pathlib.Path(tmp)
        for path in module.parent.glob("*.py"):
            shutil.copy(path, work / path.name)
        shutil.copy(test, work / test.name)
        (work / module.name).write_text(text, encoding="utf-8")
        try:
            run = subprocess.run([sys.executable, test.name], cwd=work, capture_output=True,
                                 text=True, timeout=60)
        except subprocess.TimeoutExpired:
            return "timeout"
        return "" if run.returncode == 0 else (run.stderr or run.stdout or "failed")[-2000:]


def fix(module: pathlib.Path, rust: str, test: pathlib.Path, ask=model.write_code, rounds=3) -> bool:
    """`test` is written by a person; the model never changes it."""
    original = module.read_text(encoding="utf-8")
    before = len(TODO.findall(original))
    error = ""
    for _ in range(rounds):
        prompt = ("Finish this Rust to Python translation. Reply with the whole Python file only.\n"
                  f"# Rust\n{rust}\n# Python\n{original}\n# Last error\n{error}")
        candidate = extract_code(ask(prompt))
        try:
            ast.parse(candidate)
        except SyntaxError as exc:
            error = f"SyntaxError: {exc}"
            continue
        if len(TODO.findall(candidate)) >= before:
            error = "TODO count did not go down"
            continue
        error = passes(module, candidate, test)
        if not error:
            module.write_text(candidate, encoding="utf-8")
            return True
    return False


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=pathlib.Path)
    parser.add_argument("--fix")
    parser.add_argument("--rust", type=pathlib.Path)
    parser.add_argument("--test", type=pathlib.Path)
    args = parser.parse_args()
    if args.fix:
        if not (args.rust and args.test):
            parser.error("--fix needs --rust and --test")
        ok = fix(args.directory / f"{args.fix}.py", args.rust.read_text(encoding="utf-8"), args.test)
        print("fixed" if ok else "not fixed")
        sys.exit(0 if ok else 1)
    result = report(args.directory)
    print(f"TODO total: {result['total']}  syntax errors: {len(result['broken'])}")
    for name, count in result["kinds"].most_common():
        print(f"  {name}: {count}")
    for name, count in sorted(result["files"].items(), key=lambda item: item[1])[:10]:
        print(f"  near done: {name} {count}")


if __name__ == "__main__":
    main()
