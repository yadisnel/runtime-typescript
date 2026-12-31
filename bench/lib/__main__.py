"""Measures a scenario: `bench/run.sh <scenario>`, which prepares the applications before."""

import dataclasses
import datetime
import json
import os
import pathlib
import sys

import answers
import goals
import loads
import machine
import options
import prepare
import reference
import report
import scenarios
import servers
import slowdown
import special
import stats

MOST_REPEATS = 3
ROOT = pathlib.Path(__file__).resolve().parents[2]
README = ROOT / "bench" / "README.md"
BASELINES = ROOT / "bench" / "scenarios" / "reference"
LOG = ROOT / "target" / "bench" / "servers.log"


class TooHot(Exception):
    """A machine that heat slows down in every round."""


def cool_round(measure) -> dict[str, float]:
    """A round without a core that heat has slowed down: one that has it is thrown away and measured again."""
    for _ in range(MOST_REPEATS):
        before = machine.throttles()
        found = measure()
        if machine.throttles() == before:
            return found
    raise TooHot(f"heat slows the cores down in {MOST_REPEATS} rounds in a row")


def measured(asked, target: servers.Target, client, cpus: list[int], made: dict) -> dict[str, float]:
    """A round of the scenario that is asked, with one program."""
    name = asked.scenario

    def once() -> dict[str, float]:
        if name == "size":
            return special.size(pathlib.Path(target.command[0]))
        if name == "client":
            upstream = servers.Target("axum", tuple(made["axum"]["command"]))
            with servers.running(upstream, client.cpus, LOG):
                return special.client_rate(list(target.command), cpus, f"http://127.0.0.1:{servers.PORT}/json")
        if name == "dev-cycle":
            developed = dataclasses.replace(target, ready=special.ROUTE, seconds=special.BUILD_SECONDS)
            with servers.running(developed, cpus, LOG):
                return special.dev_cycle(pathlib.Path(target.command[-1]), servers.PORT)
        with servers.running(target, cpus, LOG) as (process, startup_ms):
            if name == "slow-clients":
                return special.slow_clients(process.pid, servers.PORT)
            if name == "profile":
                return scenarios.profiled(client)
            with slowdown.slowed(process.pid, asked.slowed):
                return scenarios.round_of(scenarios.ALL[name], client, startup_ms)

    return cool_round(once)


def all_rounds(targets: list[servers.Target], count: int, one) -> dict[str, dict]:
    """The rounds of every application, one of each in turn. One that fails says why instead of its numbers."""
    series: dict[str, dict[str, list[float]]] = {target.name: {} for target in targets}
    reasons: dict[str, str] = {}
    for _ in range(count):
        for target in targets:
            if target.name in reasons:
                continue
            try:
                found = one(target)
            except (answers.WrongAnswer, loads.FailedLoad, servers.NoServer) as error:
                reasons[target.name] = str(error)
                continue
            for name, value in found.items():
                series[target.name].setdefault(name, []).append(value)
    return {
        name: {"reason": reasons[name], "metrics": {}}
        if name in reasons
        else {"metrics": {metric: stats.summary(rounds) for metric, rounds in own.items()}}
        for name, own in series.items()
    }


def against_baseline(result: dict) -> list[str]:
    """What the gate finds. The first run on an architecture has nothing to compare with, and says so."""
    file = BASELINES / f"{result['machine']['arch']}.json"
    if not file.is_file():
        return [f"no baseline in {file.relative_to(ROOT)}: copy the result of a build that is known to be right"]
    baseline = json.loads(file.read_text(encoding="utf-8"))
    wrong = [key for key in ("cpu", "cores") if baseline["machine"][key] != result["machine"][key]]
    if wrong:
        return [f"the baseline is of another machine: its {key} is {baseline['machine'][key]}" for key in wrong]
    own = result["targets"]["rt"]
    if "reason" in own:
        return [own["reason"]]
    return reference.problems(baseline["targets"]["rt"]["metrics"], own["metrics"])


def run(given: list[str]) -> int:
    asked = options.read(given)
    scenario = scenarios.ALL[asked.scenario]
    if scenario.needs_database and not os.environ.get("DATABASE_URL"):
        print("bench: this scenario needs the PostgreSQL of DATABASE_URL", file=sys.stderr)
        return 2
    names = scenario.programs or asked.targets
    cpus = sorted(os.sched_getaffinity(0))
    try:
        own, others = machine.split(cpus, asked.cores)
        made = prepare.make(ROOT, [*names, *scenario.helpers, "oha"])
    except (machine.TooSmall, prepare.NotReady) as error:
        print(f"bench: {error}", file=sys.stderr)
        return 2
    targets = [servers.Target(name, tuple(made[name]["command"])) for name in names]
    client = scenarios.Client(others, made["oha"]["command"][0])
    found = all_rounds(targets, asked.rounds, lambda target: measured(asked, target, client, own, made))
    day = datetime.date.today().isoformat()
    result = {
        "scenario": asked.scenario,
        "day": day,
        "commit": machine.commit(ROOT),
        "machine": machine.described(cpus) | {"server_cores": len(own), "client_cores": len(others)},
        "versions": {name: tool["version"] for name, tool in made.items()},
        "targets": found,
    }
    if asked.slowed:
        result["slowed"] = asked.slowed
    file = report.write(asked.out, day, result)
    print("\n".join([*report.rows(result), "", *goals.lines(result), f"bench: {file}"]))
    problems = against_baseline(result) if asked.scenario == "reference" else []
    for problem in problems:
        print(f"bench: {problem}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--table"]:
        report.update(README, ROOT / "bench" / "results")
        sys.exit(0)
    sys.exit(run(sys.argv[1:]))
