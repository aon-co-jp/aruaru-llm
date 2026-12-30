#!/usr/bin/env python3
"""aruaru-llm and AI library updater (standard library only).

  update.py hardware              show the CPU, GPU and NPU that were detected
  update.py check                 show the newest versions; downloads nothing
  update.py app   --apply         download the newest release, verify SHA-256, test, then switch
  update.py libs  --apply         install the enabled libraries at their newest version in a new virtualenv, test, switch
  update.py hardware              print the CPU features, GPU and NPU found (libraries with "needs" follow this)
  update.py rollback app|libs     go back to the previous one
  update.py path app|libs         print the folder in use (libs: its bin/python is the interpreter to call)
Without --apply nothing is changed. A failed download, check or test keeps the current version.
Home folder: ARUARU_HOME (default ~/.aruaru-llm). The Rust server and the Python server use the same folder:
current-app.txt and current-libs.txt hold the folder in use.
"""
import hashlib
import json
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tarfile
import urllib.request
import zipfile

import hardware

HERE = pathlib.Path(__file__).resolve().parent
REPO = "aon-co-jp/aruaru-llm"
MAX_BYTES = 500_000_000


def home():
    return pathlib.Path(os.environ.get("ARUARU_HOME", pathlib.Path.home() / ".aruaru-llm"))


def get_json(url):
    request = urllib.request.Request(url, headers={"User-Agent": "aruaru-llm-updater"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def version(tag):
    parts = tag.lstrip("v").split(".")
    return tuple(int(p) for p in parts) if all(p.isdigit() for p in parts) else ()


def current(kind):
    pointer = home() / f"current-{kind}.txt"
    return pathlib.Path(pointer.read_text(encoding="utf-8").strip()) if pointer.exists() else None


def switch(kind, folder):
    """Point current-<kind> at folder; remember the old one for rollback. The write is atomic."""
    home().mkdir(parents=True, exist_ok=True)
    old = current(kind)
    if old and old != folder:
        (home() / f"previous-{kind}.txt").write_text(str(old), encoding="utf-8")
    temp = home() / f"current-{kind}.tmp"
    temp.write_text(str(folder), encoding="utf-8")
    os.replace(temp, home() / f"current-{kind}.txt")


def rollback(kind):
    previous = home() / f"previous-{kind}.txt"
    if not previous.exists() or not pathlib.Path(previous.read_text(encoding="utf-8")).is_dir():
        raise SystemExit("no previous version")
    switch(kind, pathlib.Path(previous.read_text(encoding="utf-8")))


def asset_name(system=None, machine=None):
    system, machine = system or platform.system(), (machine or platform.machine()).lower()
    if machine not in ("x86_64", "amd64"):
        return None
    return {"Linux": "aruaru-llm-linux-x86_64.tar.gz", "Windows": "aruaru-llm-windows-x86_64.zip"}.get(system)


def download(url, path, digest):
    """Download to path and require the SHA-256 published with the release."""
    if not url.startswith(f"https://github.com/{REPO}/releases/download/"):
        raise ValueError("unexpected download address")
    if not (digest or "").startswith("sha256:"):
        raise ValueError("the release has no SHA-256; not installing")
    total, sha = 0, hashlib.sha256()
    with urllib.request.urlopen(url, timeout=600) as response, open(path, "wb") as out:
        while chunk := response.read(1 << 20):
            total += len(chunk)
            if total > MAX_BYTES:
                raise ValueError("download too large")
            sha.update(chunk)
            out.write(chunk)
    if sha.hexdigest() != digest[7:]:
        path.unlink()
        raise ValueError("SHA-256 mismatch")


def unpack(archive, folder):
    if archive.name.endswith(".zip"):
        with zipfile.ZipFile(archive) as z:
            for name in z.namelist():
                if not (folder / name).resolve().is_relative_to(folder.resolve()):
                    raise ValueError("unsafe path in archive")
            z.extractall(folder)
    else:
        with tarfile.open(archive) as t:
            t.extractall(folder, filter="data")


def healthy(binary):
    """Start the new server on a spare local port and ask /healthz."""
    import socket
    import time
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    env = {**os.environ, "ARUARU_LLM_BIND": f"127.0.0.1:{port}", "ARUARU_LLM_AUTO_MODEL": "0"}
    server = subprocess.Popen([str(binary)], cwd=binary.parent, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(30):
            time.sleep(1)
            if server.poll() is not None:
                return False
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{port}/healthz", timeout=2).close()
                return True
            except OSError:
                continue
        return False
    finally:
        server.terminate()


def update_app(release, apply, fetch=download, test=healthy):
    tag = release["tag_name"]
    wanted = asset_name()
    asset = next((a for a in release["assets"] if a["name"] == wanted), None)
    if not asset or not version(tag):
        return f"no package for this computer in {tag}"
    folder = home() / "versions" / tag
    if current("app") == folder:
        return f"already {tag}"
    if not apply:
        return f"{tag} is available ({asset['size'] // 1_000_000} MB). Run with --apply"
    folder.mkdir(parents=True, exist_ok=True)
    archive = folder / asset["name"]
    fetch(asset["browser_download_url"], archive, asset.get("digest"))
    unpack(archive, folder)
    names = ("aruaru-llm", "aruaru-llm.exe")
    binary = next((p for p in sorted(folder.rglob("*")) if p.name in names and p.is_file()), None)
    if not binary:
        return "no program in the package; kept the current version"
    binary.chmod(0o755)
    if not test(binary):
        return f"{tag} did not start; kept the current version"
    switch("app", folder)
    return f"switched to {tag}"


def hardware(root=pathlib.Path("/"), which=shutil.which):
    """What this computer has. Linux reads /proc and /dev; elsewhere only the GPU tool check works."""
    cpu = root / "proc" / "cpuinfo"
    text = cpu.read_text(errors="replace") if cpu.exists() else ""
    flags = set()
    for line in text.splitlines():
        if line.lower().startswith(("flags", "features")):
            flags.update(line.split(":", 1)[-1].split())
    accel = root / "dev" / "accel"
    return {
        "cpu": sorted(flags & {"avx2", "avx512f", "avx512_vnni", "amx_tile", "fma", "asimd", "sve", "asimddp", "i8mm"}),
        "gpu": [name for name, tool in (("nvidia", "nvidia-smi"), ("amd", "rocm-smi")) if which(tool)],
        "npu": sorted(p.name for p in accel.iterdir()) if accel.is_dir() else [],
    }


def enabled_libraries(found=None):
    data = json.loads((HERE / "libraries.json").read_text(encoding="utf-8"))
    found = found or hardware()
    have = set(found["gpu"]) | set(found["cpu"]) | ({"npu"} if found["npu"] else set())
    return [x for x in data["libraries"] if x["enabled"] and x["use"] == "call" and x.get("needs", "") in have | {""}]


def latest_pypi(name):
    return get_json(f"https://pypi.org/pypi/{name}/json")["info"]["version"]


def update_libs(pins, apply, run=subprocess.run):
    """pins: [(library, version)]. A new virtualenv per set of versions; switch only if every import works."""
    key = hashlib.sha256(json.dumps([(x["name"], v) for x, v in pins]).encode()).hexdigest()[:12]
    folder = home() / "libs" / key
    listing = ", ".join(f"{x['name']} {v}" for x, v in pins)
    if current("libs") == folder:
        return f"already newest: {listing}"
    if not apply:
        return f"would install: {listing}. Run with --apply"
    python = folder / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    steps = [
        [sys.executable, "-m", "venv", str(folder)],
        # wheels only: no build scripts from source packages run during installation
        [str(python), "-m", "pip", "install", "--only-binary=:all:", *[f"{x['name']}=={v}" for x, v in pins]],
        [str(python), "-I", "-c", "import " + ", ".join(x["import"] for x, _ in pins)],
    ]
    for step in steps:
        if run(step).returncode:
            return "install or import failed; kept the current libraries"
    switch("libs", folder)
    return f"switched to: {listing}"


def main(argv):
    command, apply = (argv[:1] or ["check"])[0], "--apply" in argv
    if command == "rollback" and argv[1:2] and argv[1] in ("app", "libs"):
        rollback(argv[1])
        print("rolled back", argv[1])
    elif command == "hardware":
        print(json.dumps(hardware()))
    elif command == "hardware":
        print(json.dumps(hardware.detect(), indent=1))
    elif command == "path" and argv[1:2] and argv[1] in ("app", "libs"):
        print(current(argv[1]) or "")
    elif command in ("check", "app", "libs"):
        if command != "libs":
            release = get_json(f"https://api.github.com/repos/{REPO}/releases/latest")
            print(update_app(release, apply and command == "app"))
        if command != "app":
            pins = [(x, latest_pypi(x["name"])) for x in enabled_libraries()]
            print(update_libs(pins, apply and command == "libs"))
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
