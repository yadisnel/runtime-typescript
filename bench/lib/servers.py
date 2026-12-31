"""The servers of the measures: how each one starts, when it answers and what it costs."""

import contextlib
import dataclasses
import os
import pathlib
import subprocess
import time
import urllib.error
import urllib.request

import machine

PORT = 8080
# Where a program of rt says that it is ready. The others have no such address.
HEALTH = "/_rt/health"
READY_SECONDS = 30.0
STEP_SECONDS = 0.0005
STOP_SECONDS = 10.0
OK = 200


class NoServer(Exception):
    """A server that does not start or that ends by itself."""


@dataclasses.dataclass(frozen=True)
class Target:
    """An application: the command that starts it, the address that says that it is ready and how long that may take."""

    name: str
    command: tuple[str, ...]
    ready: str = "/plaintext"
    seconds: float | None = None


def answers(path: str) -> bool:
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{PORT}{path}", timeout=1) as answer:
            return answer.status == OK
    except (urllib.error.URLError, OSError):
        return False


def wait(process: subprocess.Popen, path: str, seconds: float) -> None:
    end = time.monotonic() + seconds
    while not answers(path):
        if process.poll() is not None:
            raise NoServer(f"it ended with {process.returncode} before its first answer")
        if time.monotonic() > end:
            raise NoServer(f"no answer in {seconds:.0f} s")
        time.sleep(STEP_SECONDS)


def stop(process: subprocess.Popen) -> None:
    process.terminate()
    try:
        process.wait(STOP_SECONDS)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


@contextlib.contextmanager
def running(target: Target, cpus: list[int], log: pathlib.Path):
    """The server on its cores, ready, with the milliseconds that it took to give its first answer."""
    if answers(target.ready):
        raise NoServer(f"something else answers at the port {PORT}")
    cores = str(len(cpus))
    environment = os.environ | {"PORT": str(PORT), "RT_CORES": cores, "CORES": cores}
    with log.open("ab") as out:
        begin = time.monotonic()
        command = ["taskset", "-c", machine.text_of(cpus), *target.command]
        process = subprocess.Popen(command, env=environment, stdout=out, stderr=out)
        try:
            wait(process, target.ready, target.seconds or READY_SECONDS)
            yield process, (time.monotonic() - begin) * 1000
        finally:
            stop(process)


def resident_bytes(status: str) -> int:
    """The memory in the text of `/proc/<pid>/status`."""
    line = next(line for line in status.splitlines() if line.startswith("VmRSS:"))
    return int(line.split()[1]) * 1024
