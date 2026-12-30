"""The machine of the measures: which cores serve, which ones ask, and what the results say of it."""

import os
import pathlib
import platform
import subprocess

CPUS = pathlib.Path("/sys/devices/system/cpu")
INFO = pathlib.Path("/proc/cpuinfo")
MODEL_KEYS = ("model name", "CPU part")


class TooSmall(Exception):
    """A machine without cores for the server and for the load."""


def split(cpus: list[int], wanted: int | None) -> tuple[list[int], list[int]]:
    """The cores of the server and those of the load, which share none."""
    servers = len(cpus) // 2 if wanted is None else wanted
    if servers < 1 or servers >= len(cpus):
        raise TooSmall(f"{wanted or 'half'} of {len(cpus)} cores for the server leaves none for one of the two")
    return cpus[:servers], cpus[servers:]


def text_of(cpus: list[int]) -> str:
    """The list as `taskset -c` takes it."""
    return ",".join(str(cpu) for cpu in cpus)


def model(info: str) -> str:
    """The name of the CPU in the text of `/proc/cpuinfo`; the part number on arm64, which has no name there."""
    lines = [line.split(":", 1) for line in info.splitlines() if ":" in line]
    values = {key.strip(): value.strip() for key, value in reversed(lines)}
    return next((values[key] for key in MODEL_KEYS if key in values), "unknown")


def throttles(folder: pathlib.Path = CPUS) -> int | None:
    """How many times heat has slowed a core down since the start; None on a machine that does not count them."""
    files = sorted(folder.glob("cpu[0-9]*/thermal_throttle/core_throttle_count"))
    return sum(int(file.read_text(encoding="ascii")) for file in files) if files else None


def commit(root: pathlib.Path) -> str:
    """The commit of the tree, with a mark when it has changes. Without git, the variable of the image says it."""
    asked = ["git", "-C", str(root), "describe", "--always", "--abbrev=40", "--dirty"]
    try:
        return subprocess.run(asked, capture_output=True, text=True, check=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return os.environ.get("RT_BENCH_COMMIT", "unknown")


def described(cpus: list[int]) -> dict:
    return {
        "cpu": model(INFO.read_text(encoding="utf-8")),
        "cores": len(cpus),
        "arch": platform.machine(),
        "kernel": platform.release(),
        "counts_throttling": throttles() is not None,
    }
