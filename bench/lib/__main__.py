"""Measures a scenario: `bench/run.sh <scenario>`, which prepares the applications before."""

import argparse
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
import proof
import reference
import report
import scenarios
import servers
import slowdown
import special
import tools
import stats

MOST_REPEATS = 3
SMOKE_SECONDS = 1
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
                address = f"http://127.0.0.1:{servers.PORT}/json"
                seconds = client.lasting(special.CLIENT_SECONDS)
                return special.client_rate(list(target.command), cpus, address, seconds)
        if name == "dev-cycle":
            developed = dataclasses.replace(target, ready=special.ROUTE, seconds=special.BUILD_SECONDS)
            with servers.running(developed, cpus, LOG):
                saves = 1 if asked.smoke else special.SAVES
                return special.dev_cycle(pathlib.Path(target.command[-1]), servers.PORT, saves)
        if name == "command":
            return special.command_ms(list(target.command), cpus)
        if name == "prepare":
            return special.prepare_ms(list(target.command), cpus, os.environ["DATABASE_URL"])
        if name == "locales":
            return special.growth(pathlib.Path(target.command[0]))
        if name == "tools":
            rt, folder = target.command
            return tools.times(rt, pathlib.Path(folder), cpus, 1 if asked.smoke else None)
        if name == "resolver":
            return special.resolve_ms(list(target.command), cpus)
        log = pathlib.Path(os.devnull) if scenarios.ALL[name].writes_much else LOG
        with servers.running(target, cpus, log) as (process, startup_ms):
            if name == "slow-clients":
                return special.slow_clients(process.pid, servers.PORT)
            if name == "reads":
                return scenarios.beside_reads(client)
            if name == "floods":
                return scenarios.flooded(client)
            if name == "grade":
                return special.grade(made["lighthouse"]["command"], client.cpus, servers.PORT)
            if name == "query":
                return scenarios.beside_query(client)
            if name == "holes":
                return scenarios.holes(client)
            if name == "sockets":
                return special.sockets(process.pid, made["sockets"]["command"], client.cpus, servers.PORT)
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


def compared(baseline: dict, result: dict) -> list[str]:
    """What the gate finds in a result next to another of the same machine."""
    for one in (baseline, result):
        if "reason" in one["targets"]["rt"]:
            return [one["targets"]["rt"]["reason"]]
    return reference.problems(baseline["targets"]["rt"]["metrics"], result["targets"]["rt"]["metrics"])


def baseline_of(result: dict) -> pathlib.Path:
    return BASELINES / f"{result['machine']['arch']}.json"


def against_baseline(result: dict) -> list[str]:
    """What the gate finds. The first run on an architecture has nothing to compare with, and says so."""
    file = baseline_of(result)
    if not file.is_file():
        return [f"no baseline in {file.relative_to(ROOT)}: make it with --keep, of a build that is known to be right"]
    baseline = json.loads(file.read_text(encoding="utf-8"))
    wrong = [key for key in ("cpu", "cores", "server_cores", "client_cores") if baseline["machine"][key] != result["machine"][key]]
    if wrong:
        return [f"the baseline is of another machine: its {key.replace("_", " ")} is {baseline['machine'][key]}" for key in wrong]
    return compared(baseline, result)


def keep(result: dict) -> list[str]:
    """Makes a result the baseline of its machine, unless its rounds vary too much to compare anything with it."""
    problems = compared(result, result)
    if not problems:
        file = baseline_of(result)
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"bench: {file}")
    return problems


def failed(result: dict) -> list[str]:
    """The programs of a result that have a reason and no numbers."""
    return [f"{name}: {own['reason']}" for name, own in result["targets"].items() if "reason" in own]


def ended(problems: list[str], right: str) -> int:
    """Says what is wrong, or `right` when nothing is, and gives the code of the run."""
    for problem in problems:
        print(f"bench: {problem}", file=sys.stderr)
    if not problems:
        print(f"bench: {right}")
    return 1 if problems else 0


def ready_at(scenario: scenarios.Scenario, name: str) -> str:
    """The address whose first answer says that a program has started."""
    return servers.HEALTH if scenario.startup and name == "rt" else scenario.ready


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
    targets = [servers.Target(name, tuple(made[name]["command"]), ready_at(scenario, name)) for name in names]
    client = scenarios.Client(others, made["oha"]["command"][0], SMOKE_SECONDS if asked.smoke else None)

    def measure(slowed: int) -> dict:
        turn = argparse.Namespace(**vars(asked) | {"slowed": slowed})
        rounds = 1 if asked.smoke else asked.rounds
        result = {
            "scenario": asked.scenario,
            "day": datetime.date.today().isoformat(),
            "commit": machine.commit(ROOT),
            "machine": machine.described(cpus) | {"server_cores": len(own), "client_cores": len(others)},
            "versions": {name: tool["version"] for name, tool in made.items()},
            "targets": all_rounds(targets, rounds, lambda target: measured(turn, target, client, own, made)),
        }
        return result | {"slowed": slowed} if slowed else result

    if asked.smoke:
        return ended(failed(measure(0)), f"{asked.scenario} works")
    if asked.prove:
        return ended(proof.problems(measure, compared), "the gate finds a server that is slower, and passes the others")
    return concluded(asked, measure(asked.slowed))


def ran(given: list[str]) -> int:
    """[`run`], which says when the machine is too hot to measure anything."""
    try:
        return run(given)
    except TooHot as error:
        print(f"bench: {error}", file=sys.stderr)
        return 2


def concluded(asked, result: dict) -> int:
    """Writes a result, and gives the code of the run."""
    file = report.write(asked.out, result["day"], result)
    print("\n".join([*report.rows(result), "", *goals.lines(result)]))
    if asked.scenario != "reference":
        return ended([], str(file))
    return ended(keep(result) if asked.keep else against_baseline(result), str(file))


if __name__ == "__main__":
    if sys.argv[1:] == ["--table"]:
        report.update(README, ROOT / "bench" / "results")
        sys.exit(0)
    sys.exit(ran(sys.argv[1:]))
