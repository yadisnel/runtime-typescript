"""The scenarios of `contracts/api-bench.md` that load a server: the requests of each one, and what a round measures."""

import concurrent.futures
import dataclasses
import json
import pathlib
import statistics
import subprocess
import sys
import threading
import urllib.error
import urllib.request

import answers
import loads
import machine
import servers

WARM_UP_SECONDS = 5
# What a server may take to write a profile once its time is over.
PROFILE_PATIENCE = 30
PIPELINE = pathlib.Path(__file__).with_name("pipeline.lua")
MOST_THREADS = 64
# How long the latency of a page is measured.
LIMIT_SECONDS = 60
# The short requests of a server that reads a large file for another one: few enough to leave the cores free.
SHORT = "/plaintext"
SHORT_CONNECTIONS = 64
SHORT_RATE = 2000
# The requests that a connection of HTTP/2 has at once.
STREAMS = 16
FLOODS = pathlib.Path(__file__).with_name("floods.py")
READ = "/read"
READ_PATIENCE = 30
# The names of the server functions of a program, and the address of each one.
FUNCTIONS = "/_rt/fn"
# A page whose shell is made in the build, what its hole waits and its requests in a second.
HOLES = "/holes"
HOLES_WAIT_MS = 100
HOLES_RATE = 1000
IMAGE = "/_rt/img?src=picture&w=640"


@dataclasses.dataclass(frozen=True)
class Load:
    """What a client asks for during a round."""

    path: str
    connections: int = 256
    seconds: int = 15
    pipelined: int = 1


@dataclasses.dataclass(frozen=True)
class Scenario:
    """The loads whose requests per second count, and the parts of the maximum at which the latency does."""

    loads: dict[str, Load]
    rates: tuple[float, ...] = ()
    rate_seconds: int = 600
    # The load at whose rates the latency counts.
    steady: str = "json"
    startup: bool = False
    needs_database: bool = False
    # The programs of a scenario that does not compare the four applications, and what they need besides.
    programs: tuple[str, ...] = ()
    helpers: tuple[str, ...] = ()
    # The address that says that a program has started.
    ready: str = servers.Target.ready
    # Whether the server writes a line for each request, which nobody keeps.
    writes_much: bool = False


JSON = Load("/json")
PLAINTEXT = {f"{count} connections": Load("/plaintext", count, pipelined=16) for count in (256, 1024, 4096, 16_384)}
DATABASE = {
    "one query": Load("/db"),
    "20 queries": Load("/queries?queries=20"),
    "fortunes": Load("/fortunes"),
    "20 updates": Load("/updates?queries=20"),
}

ALL = {
    "plaintext": Scenario(PLAINTEXT),
    "json": Scenario({"json": JSON}),
    "db": Scenario(DATABASE, needs_database=True),
    "latency": Scenario({"json": JSON}, rates=(0.5, 0.8)),
    "startup": Scenario({}, startup=True),
    "slow-clients": Scenario({}),
    "size": Scenario({}, programs=("fullstack",)),
    "dev-cycle": Scenario({}, programs=("modules-200",)),
    "client": Scenario({}, programs=("rt client", "reqwest"), helpers=("axum",)),
    "profile": Scenario({}, programs=("rt profiled",)),
    "log": Scenario({"plaintext": Load("/plaintext"), "logged": Load("/logged")}, programs=("limits",), writes_much=True),
    "still": Scenario({"still": Load("/still")}, (0.5,), LIMIT_SECONDS, "still", programs=("limits",)),
    "image": Scenario({"image": Load(IMAGE)}, (0.5,), LIMIT_SECONDS, "image", programs=("limits",)),
    "query": Scenario({}, programs=("limits",)),
    "holes": Scenario({}, programs=("limits",)),
    "shell": Scenario({"home": Load("/")}, (0.5,), LIMIT_SECONDS, "home", programs=("fullstack server",), ready="/"),
    "reads": Scenario({}, programs=("limits",)),
    "floods": Scenario({}, programs=("limits",)),
    "grade": Scenario({}, programs=("fullstack server",), helpers=("lighthouse",), ready="/"),
    "sockets": Scenario({}, programs=("limits",), helpers=("sockets",)),
    "release": Scenario({"json": JSON}, programs=("rt", "rt development")),
    "command": Scenario({}, programs=("rt command",)),
    "prepare": Scenario({}, needs_database=True, programs=("rt sql",)),
    "locales": Scenario({}, programs=("locales",)),
    "tools": Scenario({}, programs=("rt tools",)),
    "resolver": Scenario({}, programs=("resolver",)),
    "reference": Scenario(
        {"plaintext": PLAINTEXT["256 connections"], "json": JSON},
        rates=(0.5,),
        rate_seconds=30,
        startup=True,
        programs=("rt",),
    ),
}


@dataclasses.dataclass(frozen=True)
class Client:
    """The load generators, on cores of their own."""

    cpus: list[int]
    oha: str
    # In seconds. A run that measures nothing makes every load this short.
    longest: int | None = None

    def lasting(self, seconds: int) -> int:
        return seconds if self.longest is None else min(seconds, self.longest)

    def _run(self, command: list[str], cpus: list[int] | None = None) -> str:
        pinned = ["taskset", "-c", machine.text_of(cpus or self.cpus), *command]
        ran = subprocess.run(pinned, capture_output=True, text=True, check=False)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"{command[0]} ended with {ran.returncode}: {ran.stderr.strip()}")
        return ran.stdout

    def most(self, load: Load, seconds: int) -> dict:
        """As many requests as the server takes."""
        threads = min(len(self.cpus), load.connections, MOST_THREADS)
        given = ["-t", str(threads), "-c", str(load.connections), "-d", f"{self.lasting(seconds)}s"]
        script = ["-s", str(PIPELINE)] if load.pipelined > 1 else []
        asked = ["--", str(load.pipelined)] if load.pipelined > 1 else []
        address = f"http://127.0.0.1:{servers.PORT}{load.path}"
        return loads.of_wrk(self._run(["wrk", *given, *script, address, *asked]))

    def most_of_http2(self, load: Load, seconds: int) -> dict:
        """As many requests of HTTP/2 as the server takes, from all the cores but the one of [`Client.flood`]."""
        cpus = self.cpus[:-1] or self.cpus
        threads = min(len(cpus), load.connections, MOST_THREADS)
        given = ["-t", str(threads), "-c", str(load.connections), "-m", str(STREAMS)]
        address = f"http://127.0.0.1:{servers.PORT}{load.path}"
        return loads.of_h2load(self._run(["h2load", *given, "-D", str(self.lasting(seconds)), address], cpus))

    def flood(self, seconds: int) -> int:
        """Abuses HTTP/2 from one core for `seconds`, and says how many connections the server has ended."""
        asked = [sys.executable, "-I", str(FLOODS), str(servers.PORT), str(seconds)]
        return int(self._run(asked, self.cpus[-1:]))

    def steady(self, load: Load, rate: float, seconds: int) -> dict:
        """The latencies at `rate` requests per second, from when each request had to go."""
        return loads.of_oha(self.sent(load, rate, seconds))

    def sent(self, load: Load, rate: float, seconds: int) -> str:
        """What `oha` writes after sending `rate` requests per second."""
        asked = ["-z", f"{self.lasting(seconds)}s", "-c", str(load.connections), "-q", f"{rate:.0f}"]
        address = f"http://127.0.0.1:{servers.PORT}{load.path}"
        written = ["--no-tui", "--output-format", "json"]
        return self._run([self.oha, *written, *asked, "--latency-correction", address])


def take(path: str, patience: int) -> None:
    """Asks the server for `path` and reads what it gives."""
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{servers.PORT}{path}", timeout=patience) as given:
            given.read()
    except urllib.error.HTTPError as error:
        # The error has the connection.
        error.close()
        raise


def take_profile(seconds: int) -> None:
    """Asks the server for a profile of its cores, and waits for it."""
    try:
        take(f"/_rt/debug/profile?seconds={seconds}", seconds + PROFILE_PATIENCE)
    except OSError as error:
        raise loads.FailedLoad(f"the server gives no profile: {error}") from error


def profiled(client: Client) -> dict[str, float]:
    """What the server gives with nobody asking for a profile and while it takes one. The turns go there and back, so a
    machine that gets slower changes both the same."""
    answers.check(servers.PORT, JSON.path)
    client.most(JSON, WARM_UP_SECONDS)
    found: dict[str, list[float]] = {"idle": [], "profiled": []}
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        for name in ("idle", "profiled", "profiled", "idle"):
            # The profile lasts longer than the load, which is all inside it.
            taken = pool.submit(take_profile, client.lasting(JSON.seconds) + 1) if name == "profiled" else None
            found[name].append(client.most(JSON, JSON.seconds)["requests_per_second"])
            if taken is not None:
                taken.result()
    return {f"{name} requests_per_second": statistics.fmean(rates) for name, rates in found.items()}


def flooded(client: Client) -> dict[str, float]:
    """What the server gives with HTTP/2 to those that use it well, alone and next to a client that abuses it. The turns
    go there and back, as those of [`profiled`]."""
    load = Load(SHORT)
    answers.check(servers.PORT, load.path)
    client.most_of_http2(load, WARM_UP_SECONDS)
    found: dict[str, list[float]] = {"alone": [], "flooded": []}
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        for name in ("alone", "flooded", "flooded", "alone"):
            abuses = pool.submit(client.flood, client.lasting(load.seconds) + 1) if name == "flooded" else None
            found[name].append(client.most_of_http2(load, load.seconds)["requests_per_second"])
            if abuses is not None and abuses.result() == 0:
                raise loads.FailedLoad("the server has ended no connection")
    return {f"{name} requests_per_second": statistics.fmean(rates) for name, rates in found.items()}


def read_until(over: threading.Event) -> int:
    """Asks the server to read its large file again and again, and says how many times it did."""
    count = 0
    while not over.is_set():
        take(READ, READ_PATIENCE)
        count += 1
    return count


def beside_reads(client: Client) -> dict[str, float]:
    """The latencies of short requests while another request reads a large file."""
    answers.check(servers.PORT, SHORT)
    load, over = Load(SHORT, SHORT_CONNECTIONS), threading.Event()
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        reader = pool.submit(read_until, over)
        try:
            numbers = client.steady(load, SHORT_RATE, load.seconds)
        finally:
            over.set()
        try:
            count = reader.result()
        except OSError as error:
            raise loads.FailedLoad(f"the server does not read its file: {error}") from error
    return {"reads": count} | {name: value for name, value in numbers.items() if name.endswith("_ms")}


def query_address() -> str:
    """The address of the only server function of the program, with its input."""
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{servers.PORT}{FUNCTIONS}", timeout=READ_PATIENCE) as answer:
            (name,) = json.load(answer)["functions"]
    except (OSError, ValueError) as error:
        raise loads.FailedLoad(f"the server does not say which function it has: {error}") from error
    return f"{FUNCTIONS}/{name}?i=7"


def beside_query(client: Client) -> dict[str, float]:
    """What a query whose function does nothing takes more than a route that does nothing, at the same rate."""
    found = {}
    for name, path in (("route", SHORT), ("query", query_address())):
        answers.check(servers.PORT, path)
        load = Load(path, SHORT_CONNECTIONS)
        found[f"{name} p50_ms"] = client.steady(load, SHORT_RATE, load.seconds)["p50_ms"]
    return found | {"added_ms": found["query p50_ms"] - found["route p50_ms"]}


def holes(client: Client) -> dict[str, float]:
    """The time until the first byte of a page whose holes wait, and until its last one."""
    load = Load(HOLES)
    answers.check(servers.PORT, load.path)
    client.steady(load, HOLES_RATE, WARM_UP_SECONDS)
    written = client.sent(load, HOLES_RATE, LIMIT_SECONDS)
    whole = loads.of_oha(written)["p50_ms"]
    if whole < HOLES_WAIT_MS:
        raise loads.FailedLoad(f"the page ends after {whole:g} ms, before its holes")
    times = {f"first byte {name}": value for name, value in loads.first_bytes(written).items()}
    return times | {"whole p50_ms": whole}


def round_of(scenario: Scenario, client: Client, startup_ms: float) -> dict[str, float]:
    """The metrics of a round against the server that runs, which `startup_ms` took to answer."""
    found = {"startup_ms": startup_ms} if scenario.startup else {}
    for name, load in scenario.loads.items():
        answers.check(servers.PORT, load.path)
        client.most(load, WARM_UP_SECONDS)
        rate = client.most(load, load.seconds)["requests_per_second"]
        found[f"{name} requests_per_second"] = rate
    for part in scenario.rates:
        numbers = client.steady(
            scenario.loads[scenario.steady], found[f"{scenario.steady} requests_per_second"] * part, scenario.rate_seconds
        )
        times = {name: value for name, value in numbers.items() if name.endswith("_ms")}
        found |= {f"{scenario.steady} at {part * 100:.0f} % {name}": value for name, value in times.items()}
    return found
