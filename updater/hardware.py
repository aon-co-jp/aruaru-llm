"""What this computer has (CPU instruction sets, GPU, NPU). Detection only reads; it installs nothing.
The same facts open-cpu reports for CPUs, plus GPU and NPU, in plain Python so the updater can use them."""
import os
import pathlib
import platform
import shutil
import subprocess

WANTED = ("sse4_2", "avx", "avx2", "fma", "avx512f", "avx512bw", "avx512_vnni", "amx_tile", "asimd", "sve")


def cpu_features(text):
    for line in text.splitlines():
        if line.lower().startswith(("flags", "features")):
            found = set(line.split(":", 1)[1].split())
            return [f for f in WANTED if f in found]
    return []


def read(path):
    try:
        return pathlib.Path(path).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def gpus(which=shutil.which, run=subprocess.run, root="/sys/class/drm"):
    found = []
    if which("nvidia-smi"):
        out = run(["nvidia-smi", "--query-gpu=name,memory.total,driver_version", "--format=csv,noheader"], capture_output=True, text=True, timeout=20)
        if out.returncode == 0:
            found += [{"vendor": "nvidia", "info": line.strip()} for line in out.stdout.splitlines() if line.strip()]
    for card in sorted(pathlib.Path(root).glob("card[0-9]*/device/vendor")):
        vendor = {"0x1002": "amd", "0x8086": "intel"}.get(read(card).strip())
        if vendor:
            found.append({"vendor": vendor, "info": card.parent.parent.name})
    return found


def npus(root="/sys/class/accel"):
    """Linux puts NPUs under /sys/class/accel (intel_vpu, amdxdna, ...). Windows and macOS are not detected."""
    return [read(p / "device/uevent").split("\n")[0].replace("DRIVER=", "") or p.name for p in sorted(pathlib.Path(root).glob("accel*"))]


def detect():
    return {
        "os": platform.system(),
        "machine": platform.machine().lower(),
        "cores": os.cpu_count(),
        "cpu": cpu_features(read("/proc/cpuinfo")),
        "gpu": gpus(),
        "npu": npus(),
    }


def onnxruntime_package(hw):
    """The ONNX Runtime package that can use this hardware (same import name for all of them)."""
    vendors = {g["vendor"] for g in hw["gpu"]}
    if "nvidia" in vendors and hw["os"] in ("Linux", "Windows"):
        return "onnxruntime-gpu"
    if hw["os"] == "Windows" and vendors:
        return "onnxruntime-directml"
    if "intel" in vendors or any("vpu" in n for n in hw["npu"]):
        return "onnxruntime-openvino"
    return "onnxruntime"
