"""Codex 風: 依頼と今のファイルから、ファイル一式を作る。サーバーは何も実行せず、書き込みもしない。
Codex-style: build a set of files from a request and the current files. Nothing is executed or written here."""
import base64
import io
import re
import zipfile

SYSTEM = (
    "You are a coding agent that builds websites and phone web apps (PWA) with plain HTML, CSS and JavaScript. "
    "Always include index.html; for a phone app also include manifest.webmanifest. "
    "Output every new or changed file completely, each as:\n=== FILE: path ===\n<content>\n=== END ===\n"
    "You may add a short explanation outside the blocks."
)
BLOCK = re.compile(r"^=== FILE: (.+?) ===\n(.*?)^=== END ===[ \t]*$", re.M | re.S)
NAME = re.compile(r"[A-Za-z0-9_-][A-Za-z0-9_.-]*(/[A-Za-z0-9_-][A-Za-z0-9_.-]*){0,4}")
MAX_FILES, MAX_SIZE = 30, 200_000


def check(files):
    """相対の安全な名前と大きさだけを通す。 / Allow only safe relative names within the size limit."""
    if len(files) > MAX_FILES or sum(len(n) + len(t) for n, t in files.items()) > MAX_SIZE \
            or not all(NAME.fullmatch(n) for n in files):
        raise ValueError("unsafe or too large files")


def messages(task, files):
    now = "".join("=== FILE: %s ===\n%s\n=== END ===\n" % item for item in files.items())
    return [{"role": "system", "content": SYSTEM},
            {"role": "user", "content": ("Current files:\n" + now if now else "") + "Request: " + task}]


def build(reply, files):
    """返事のファイルを今のファイルに重ね、zip も作る。 / Merge the reply into the current files and zip them."""
    new = {name.strip(): text for name, text in BLOCK.findall(reply.replace("\r\n", "\n"))}
    merged = {**files, **new}
    check(merged)
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", zipfile.ZIP_DEFLATED) as z:
        for name, text in merged.items():
            z.writestr(name, text)
    return {"files": merged, "changed": sorted(new), "note": BLOCK.sub("", reply).strip(),
            "zip": base64.b64encode(data.getvalue()).decode()}
