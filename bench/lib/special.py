"""The scenarios that do not load a server: the memory of a request, the size of an executable and the HTTP client."""

import os
import pathlib
import resource
import socket
import subprocess
import time

import loads
import machine
import servers

CONNECTIONS = 10_000
# What a client writes at once, before it goes on with a byte each second.
BEGIN = b"GET /plaintext HTTP/1.1\r\nHost: localhost\r\nX-Slow: "
# Less, with the time to connect, than the 5 seconds that rt gives by default to the head of a request.
SLOW_SECONDS = 3
SPARE_FILES = 100
PROCESSES = pathlib.Path("/proc")
CLIENT_SECONDS = 15
CLIENT_WORKERS = 256


def family(process: int, folder: pathlib.Path = PROCESSES) -> list[int]:
    """The process and those that it has started."""
    children = [int(pid) for file in folder.glob(f"{process}/task/*/children") for pid in file.read_text().split()]
    return [process, *(pid for child in children for pid in family(child, folder))]


def resident(process: int, folder: pathlib.Path = PROCESSES) -> int:
    texts = [(folder / str(pid) / "status").read_text(encoding="utf-8") for pid in family(process, folder)]
    return sum(servers.resident_bytes(text) for text in texts)


def connected(count: int, port: int) -> list[socket.socket]:
    """`count` clients, each one in the middle of the head of its request."""
    own = []
    for _ in range(count):
        client = socket.create_connection(("127.0.0.1", port))
        own.append(client)
        client.sendall(BEGIN)
    return own


def is_open(client: socket.socket) -> bool:
    """Whether the server still waits for the request: it has neither answered nor closed."""
    client.setblocking(False)
    try:
        client.recv(1)
    except BlockingIOError:
        return True
    except OSError:
        return False
    return False


def slow_clients(process: int, port: int, count: int = CONNECTIONS, seconds: int = SLOW_SECONDS) -> dict[str, float]:
    """The memory of each request that is on its way, of clients that write a byte each second."""
    _, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    if hard != resource.RLIM_INFINITY and hard < count + SPARE_FILES:
        raise loads.FailedLoad(f"the machine lets a process open {hard} files, and {count} clients need more")
    resource.setrlimit(resource.RLIMIT_NOFILE, (count + SPARE_FILES, hard))
    before = resident(process)
    clients: list[socket.socket] = []
    try:
        clients = connected(count, port)
        for _ in range(seconds):
            for client in clients:
                client.sendall(b"a")
            time.sleep(1)
        after = resident(process)
        lost = sum(not is_open(client) for client in clients)
    except OSError as error:
        raise loads.FailedLoad(f"the server drops slow clients: {error}") from error
    finally:
        for client in clients:
            client.close()
    if lost:
        raise loads.FailedLoad(f"the server drops {lost} of {count} slow clients")
    return {"bytes for each request": (after - before) / count}


def size(executable: pathlib.Path) -> dict[str, float]:
    return {"executable MB": executable.stat().st_size / 1_000_000}


def client_rate(command: list[str], cpus: list[int], upstream: str) -> dict[str, float]:
    """The answers that a client gets in a second from `upstream`. Its warm-up is a shorter run."""
    cores = str(len(cpus))
    given = os.environ | {"UPSTREAM": upstream, "WORKERS": str(CLIENT_WORKERS), "CORES": cores, "RT_CORES": cores}
    pinned = ["taskset", "-c", machine.text_of(cpus), *command]
    for seconds in (2, CLIENT_SECONDS):
        ran = subprocess.run(pinned, env=given | {"SECONDS": str(seconds)}, capture_output=True, text=True, check=False)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"the client ended with {ran.returncode}: {ran.stderr.strip()[:300]}")
    return {"requests_per_second": float(ran.stdout)}
