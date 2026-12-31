"""The scenarios that do not load a server: the memory of a request, the size of an executable, the
HTTP client and the time from a save to its answer under `rt dev`."""

import json
import os
import pathlib
import re
import resource
import shutil
import socket
import statistics
import subprocess
import time
import urllib.error
import urllib.request
from collections.abc import Callable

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
CLIENT_WARM_UP_SECONDS = 2
CLIENT_WORKERS = 256
ROUTE = "/bench"
ROUTE_FILE = pathlib.Path("src/routes/bench.ts")
# The module that the most others import, seven of them, with its type.
SHARED_FILE = pathlib.Path("src/lib/m006.ts")
SHARED_TYPE = "export interface Item006 {\n"
SHARED_FIELD = re.compile(r"^  added\d+\?: string;\n", re.MULTILINE)
SHARED_FUNCTION = "\nexport function shown(): string {\n"
# The first build of the project, with nothing in its cache.
BUILD_SECONDS = 300.0
SAVES = 10
SAVE_SECONDS = 30.0
STEP_SECONDS = 0.001
SOCKETS = 10_000
# What the clients wait between the last WebSocket and the first message.
IDLE_SECONDS = 5
COMMANDS = 21
# The languages that are added one at a time to an executable, and the name of the one that has none of them: those with
# the most speakers, and those whose texts have the longest orders.
LANGUAGES = ("ar", "de", "es", "fr", "hi", "ja", "ko", "pt", "ru", "zh")
ALONE = "alone"
QUERIES = 200
VISITS = 2
PREPARES = 5
# What `rt sql prepare` leaves in a project.
RECORDS = pathlib.Path(".rt/sql")


def family(process: int, folder: pathlib.Path = PROCESSES) -> list[int]:
    """The process and those that it has started."""
    children = [int(pid) for file in folder.glob(f"{process}/task/*/children") for pid in file.read_text().split()]
    return [process, *(pid for child in children for pid in family(child, folder))]


def resident(process: int, folder: pathlib.Path = PROCESSES) -> int:
    texts = [(folder / str(pid) / "status").read_text(encoding="utf-8") for pid in family(process, folder)]
    return sum(servers.resident_bytes(text) for text in texts)


def grade(command: list[str], cpus: list[int], port: int) -> dict[str, float]:
    """What Lighthouse says of the home page. The first visit, which makes the picture, does not count."""
    asked = ["taskset", "-c", machine.text_of(cpus), *command, f"http://127.0.0.1:{port}/"]
    for _ in range(VISITS):
        ran = subprocess.run(asked, capture_output=True, text=True, check=False)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"Lighthouse ended with {ran.returncode}: {ran.stderr.strip()}")
    return json.loads(ran.stdout)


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


def sockets(process: int, command: list[str], cpus: list[int], port: int, count: int = SOCKETS) -> dict[str, float]:
    """The memory of each WebSocket that says nothing, and the time from a message to the last one that gets it."""
    cores = str(len(cpus))
    address = f"ws://127.0.0.1:{port}/socket"
    given = os.environ | {"SERVER": address, "SOCKETS": str(count), "IDLE_SECONDS": str(IDLE_SECONDS), "RT_CORES": cores}
    before = resident(process)
    pinned = ["taskset", "-c", machine.text_of(cpus), *command]
    with subprocess.Popen(pinned, env=given, stdout=subprocess.PIPE, text=True) as clients:
        if clients.stdout.readline().strip() != "ready":
            clients.kill()
            raise loads.FailedLoad("the clients do not open their WebSockets")
        after = resident(process)
        written = clients.stdout.read()
    if clients.returncode != 0:
        raise loads.FailedLoad(f"the clients ended with {clients.returncode}")
    return {"bytes for each socket": (after - before) / count, "publish_ms": float(written)}


def command_ms(command: list[str], cpus: list[int]) -> dict[str, float]:
    """The median of the time that a command takes, from its start to its end."""
    pinned = ["taskset", "-c", machine.text_of(cpus), *command]
    times = []
    for _ in range(COMMANDS):
        begin = time.monotonic()
        ran = subprocess.run(pinned, stdout=subprocess.DEVNULL, check=False)
        times.append((time.monotonic() - begin) * 1000)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"the command ended with {ran.returncode}")
    return {"command_ms": statistics.median(times)}


def prepare_ms(command: list[str], cpus: list[int], address: str) -> dict[str, float]:
    """The median of the time that `rt sql prepare` takes in the project at the end of `command`, without records from
    another time. The address may have a password, so no error has it."""
    pinned = ["taskset", "-c", machine.text_of(cpus), *command, "--database", address]
    times = []
    for _ in range(PREPARES):
        shutil.rmtree(pathlib.Path(command[-1]) / RECORDS, ignore_errors=True)
        begin = time.monotonic()
        ran = subprocess.run(pinned, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, check=False)
        times.append((time.monotonic() - begin) * 1000)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"the command ended with {ran.returncode}")
        if f"prepared {QUERIES} queries" not in ran.stderr:
            raise loads.FailedLoad(f"the command did not prepare {QUERIES} queries")
    return {"prepare_ms": statistics.median(times)}


def resolve_ms(command: list[str], cpus: list[int]) -> dict[str, float]:
    """The median that the program of the graph writes."""
    pinned = ["taskset", "-c", machine.text_of(cpus), *command]
    ran = subprocess.run(pinned, stdout=subprocess.PIPE, text=True, check=False)
    if ran.returncode != 0:
        raise loads.FailedLoad(f"the resolver ended with {ran.returncode}")
    return {"resolve_ms": float(ran.stdout)}


def growth(folder: pathlib.Path) -> dict[str, float]:
    """What the executable of `folder` grows with each language."""
    alone = (folder / ALONE).stat().st_size
    return {f"{language} KiB": ((folder / language).stat().st_size - alone) / 1024 for language in LANGUAGES}


def size(executable: pathlib.Path) -> dict[str, float]:
    return {"executable MB": executable.stat().st_size / 1_000_000}


def client_rate(
    command: list[str], cpus: list[int], upstream: str, seconds: int = CLIENT_SECONDS
) -> dict[str, float]:
    """The answers that a client gets in a second from `upstream`. Its warm-up is a shorter run."""
    cores = str(len(cpus))
    given = os.environ | {"UPSTREAM": upstream, "WORKERS": str(CLIENT_WORKERS), "CORES": cores, "RT_CORES": cores}
    pinned = ["taskset", "-c", machine.text_of(cpus), *command]
    for lasting in (CLIENT_WARM_UP_SECONDS, seconds):
        ran = subprocess.run(pinned, env=given | {"SECONDS": str(lasting)}, capture_output=True, text=True, check=False)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"the client ended with {ran.returncode}: {ran.stderr.strip()[:300]}")
    # The program of rt runs in each core, and each one writes what it had.
    return {"requests_per_second": sum(float(line) for line in ran.stdout.split())}


def save_route(project: pathlib.Path, number: int) -> None:
    """Writes the route of `ROUTE`, whose answer is `number`."""
    text = f"export const GET = (): Response => new Response(\"{number}\");\n"
    (project / ROUTE_FILE).write_text(text, encoding="utf-8")


def save_shared(project: pathlib.Path, number: int) -> None:
    """Writes the shared module with another field in the type that it exports, and with objects of another type in the
    function whose result is the answer of the route, `number`. The types that others read and the instances of the
    generic functions of the library change, so a build can keep little of the one before."""
    file = project / SHARED_FILE
    text = SHARED_FIELD.sub("", file.read_text(encoding="utf-8")).partition(SHARED_FUNCTION)[0]
    text = text.replace(SHARED_TYPE, f"{SHARED_TYPE}  added{number}?: string;\n", 1)
    made = f"[{{ value{number}: {number} }}].map((one) => ({{ text{number}: String(one.value{number}) }}))"
    body = f"  return {made}.map((one) => one.text{number}).join(\"\");\n}}\n"
    file.write_text(text + SHARED_FUNCTION + body, encoding="utf-8")
    route = "import { shown } from \"../lib/m006\";\n\nexport const GET = (): Response => new Response(shown());\n"
    if (project / ROUTE_FILE).read_text(encoding="utf-8") != route:
        (project / ROUTE_FILE).write_text(route, encoding="utf-8")


def answer(port: int) -> str:
    """What the route answers, or nothing while no program does."""
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}{ROUTE}", timeout=1) as given:
            return given.read().decode()
    except (urllib.error.URLError, OSError):
        return ""


def save_ms(project: pathlib.Path, port: int, number: int, save: Callable[[pathlib.Path, int], None]) -> float:
    """The milliseconds from what `save` writes to the new answer of the route."""
    begin = time.monotonic()
    save(project, number)
    while answer(port) != str(number):
        if time.monotonic() - begin > SAVE_SECONDS:
            raise loads.FailedLoad(f"the save {number} is not served in {SAVE_SECONDS:.0f} s")
        time.sleep(STEP_SECONDS)
    return (time.monotonic() - begin) * 1000


def dev_cycle(project: pathlib.Path, port: int, saves: int = SAVES) -> dict[str, float]:
    """The median of the saves of a round, of the route and of the exported type of a module that others import. The
    first one of each, whose build has less in its cache, does not count."""
    # The rounds before have left a number in the files, and the first save has to change it.
    last = int(answer(port) or 0)
    found = {}
    for name, save in (("save_to_answer_ms", save_route), ("exported type save_to_answer_ms", save_shared)):
        save_ms(project, port, last + 1, save)
        found[name] = statistics.median(save_ms(project, port, last + 2 + turn, save) for turn in range(saves))
        last += saves + 1
    return found
