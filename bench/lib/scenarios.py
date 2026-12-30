"""The scenarios of `contracts/api-bench.md` that load a server: the requests of each one, and what a round measures."""

import dataclasses
import pathlib
import subprocess

import answers
import loads
import machine
import servers

WARM_UP_SECONDS = 5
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

    def _run(self, command: list[str]) -> str:
        pinned = ["taskset", "-c", machine.text_of(self.cpus), *command]
        ran = subprocess.run(pinned, capture_output=True, text=True, check=False)
        if ran.returncode != 0:
            raise loads.FailedLoad(f"{command[0]} ended with {ran.returncode}: {ran.stderr.strip()}")
        return ran.stdout

    def most(self, load: Load, seconds: int) -> dict:
        """As many requests as the server takes."""
        threads = min(len(self.cpus), load.connections, MOST_THREADS)
        given = ["-t", str(threads), "-c", str(load.connections), "-d", f"{seconds}s"]
        script = ["-s", str(PIPELINE)] if load.pipelined > 1 else []
        asked = ["--", str(load.pipelined)] if load.pipelined > 1 else []
        address = f"http://127.0.0.1:{servers.PORT}{load.path}"
        return loads.of_wrk(self._run(["wrk", *given, *script, address, *asked]))

    def steady(self, load: Load, rate: float, seconds: int) -> dict:
        """The latencies at `rate` requests per second, from when each request had to go."""
        given = ["-z", f"{seconds}s", "-c", str(load.connections), "-q", f"{rate:.0f}", "--latency-correction"]
        address = f"http://127.0.0.1:{servers.PORT}{load.path}"
        return loads.of_oha(self._run([self.oha, "--no-tui", "--output-format", "json", *given, address]))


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
