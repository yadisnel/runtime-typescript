"""The scenarios of `contracts/api-bench.md` that load a server: the requests of each one, and what a round measures."""

import concurrent.futures
import dataclasses
import pathlib
import statistics
import subprocess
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
    startup: bool = False
    needs_database: bool = False
    # The programs of a scenario that does not compare the four applications, and what they need besides.
    programs: tuple[str, ...] = ()
    helpers: tuple[str, ...] = ()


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

    def _run(self, command: list[str]) -> str:
        pinned = ["taskset", "-c", machine.text_of(self.cpus), *command]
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

    def steady(self, load: Load, rate: float, seconds: int) -> dict:
        """The latencies at `rate` requests per second, from when each request had to go."""
        asked = ["-z", f"{self.lasting(seconds)}s", "-c", str(load.connections), "-q", f"{rate:.0f}"]
        address = f"http://127.0.0.1:{servers.PORT}{load.path}"
        written = ["--no-tui", "--output-format", "json"]
        return loads.of_oha(self._run([self.oha, *written, *asked, "--latency-correction", address]))


def take_profile(seconds: int) -> None:
    """Asks the server for a profile of its cores, and waits for it."""
    address = f"http://127.0.0.1:{servers.PORT}/_rt/debug/profile?seconds={seconds}"
    try:
        with urllib.request.urlopen(address, timeout=seconds + PROFILE_PATIENCE) as given:
            given.read()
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


def round_of(scenario: Scenario, client: Client, startup_ms: float) -> dict[str, float]:
    """The metrics of a round against the server that runs, which `startup_ms` took to answer."""
    found = {"startup_ms": startup_ms} if scenario.startup else {}
    for name, load in scenario.loads.items():
        answers.check(servers.PORT, load.path)
        client.most(load, WARM_UP_SECONDS)
        rate = client.most(load, load.seconds)["requests_per_second"]
        found[f"{name} requests_per_second"] = rate
    for part in scenario.rates:
        numbers = client.steady(JSON, found["json requests_per_second"] * part, scenario.rate_seconds)
        times = {name: value for name, value in numbers.items() if name.endswith("_ms")}
        found |= {f"json at {part * 100:.0f} % {name}": value for name, value in times.items()}
    return found
