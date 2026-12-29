"""CPU・メモリ・GPU・VRAM の使用率。取れない値は None。"""
import shutil
import subprocess

import psutil


def gpu_usage():
    exe = shutil.which("nvidia-smi")
    if exe is None:
        return None
    query = "--query-gpu=utilization.gpu,memory.used,memory.total"
    try:
        out = subprocess.run([exe, query, "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=5)
        gpu, used, total = [float(v) for v in out.stdout.splitlines()[0].split(",")]
    except (OSError, ValueError, IndexError, subprocess.TimeoutExpired):
        return None
    return {"gpu_percent": gpu, "vram_percent": round(used * 100 / total, 1)}


def usage():
    gpu = gpu_usage()
    return {
        "cpu_percent": psutil.cpu_percent(interval=0.1),
        "memory_percent": psutil.virtual_memory().percent,
        "gpu_percent": gpu["gpu_percent"] if gpu else None,
        "vram_percent": gpu["vram_percent"] if gpu else None,
    }
