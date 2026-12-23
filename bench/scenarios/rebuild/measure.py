"""Builds a project from nothing, without a change and after a change in the body of a function, several times each.

Usage: measure.py <rt> <project>
"""

import datetime
import json
import os
import pathlib
import platform
import re
import statistics
import subprocess
import sys
import time

ROUNDS = 10
# A function whose body changes at each round, and what goes around the number that changes.
MODULE = "src/lib/m006.ts"
BODY = re.compile(r"(let total = item\.id \* )\d+( \+ item\.name\.length;)")
FIRST = 100
STAGE = re.compile(r"^ *([0-9.]+) ms  (\S.*)$")

# The most that the median of a stage may take, in milliseconds, with the criterion that says so.
LIMITS = {
    ("changed", "analysis"): (200, "008 SC-004"),
    ("changed", "lowering"): (100, "009 plan"),
    ("changed", "link"): (80, "013 SC-004"),
}


def build(rt: str, project: pathlib.Path) -> dict[str, float]:
    """The milliseconds of a build and of each of its stages."""
    start = time.perf_counter()
    ran = subprocess.run([rt, "build", "--timings"], cwd=project, capture_output=True, text=True, check=False)
    whole = (time.perf_counter() - start) * 1000
    if ran.returncode != 0:
        sys.exit(f"rebuild: rt build ended with {ran.returncode}\n{ran.stderr}")
    stages = (STAGE.match(line) for line in ran.stderr.splitlines())
    return {"build": whole} | {found[2]: float(found[1]) for found in stages if found}


def change(project: pathlib.Path, number: int) -> None:
    file = project / MODULE
    text, count = BODY.subn(rf"\g<1>{FIRST + number}\g<2>", file.read_text(encoding="utf-8"), count=1)
    if count != 1:
        sys.exit(f"rebuild: {MODULE} has no function to change")
    file.write_text(text, encoding="utf-8")


def main() -> None:
    rt, project = str(pathlib.Path(sys.argv[1]).resolve()), pathlib.Path(sys.argv[2])
    rounds: dict[str, list[dict[str, float]]] = {"first": [build(rt, project)], "same": [], "changed": []}
    # The first of each kind reads files that are not in memory yet.
    for number in range(ROUNDS + 1):
        rounds["same"].append(build(rt, project))
        change(project, number)
        rounds["changed"].append(build(rt, project))
    for kind in ("same", "changed"):
        rounds[kind] = rounds[kind][1:]
    medians = {
        kind: {stage: round(statistics.median(times.get(stage, 0.0) for times in made), 2) for stage in made[0]}
        for kind, made in rounds.items()
    }
    result = {
        "scenario": "rebuild",
        "machine": {"cpus": len(os.sched_getaffinity(0)), "arch": platform.machine(), "kernel": platform.release()},
        "median_ms": medians,
        "whole_ms": {kind: [round(times["build"], 2) for times in made] for kind, made in rounds.items()},
    }
    results = pathlib.Path("bench/results")
    results.mkdir(parents=True, exist_ok=True)
    file = results / f"{datetime.date.today()}-rebuild.json"
    file.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    failed = False
    for (kind, stage), (limit, criterion) in LIMITS.items():
        if stage not in medians[kind]:
            sys.exit(f"rebuild: `rt build --timings` tells no {stage}")
        value = medians[kind][stage]
        failed |= value >= limit
        print(f"rebuild: {kind}, {stage}: {value} ms of {limit} ({criterion})")
    print(f"rebuild: whole build: {', '.join(f'{kind} {medians[kind]["build"]} ms' for kind in medians)} -> {file}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
