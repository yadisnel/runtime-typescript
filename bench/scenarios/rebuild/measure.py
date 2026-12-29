"""Builds projects from nothing, without a change, and after a change in the body of a function, several times each.

Usage: measure.py [--target <name>] <rt> <project>...

Each project has the modules of examples/modules-200. The limits are for the first one.
"""

import argparse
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
# The host cores of 018 SC-001.
JOBS = "8"
# The modules whose function changes: one that seven modules import, the most in the example, and one that only
# `main.ts` does.
MODULES = {"shared": "src/lib/m006.ts", "leaf": "src/lib/m174.ts"}
# The line that changes at each round, and what goes around its number.
BODY = re.compile(r"(let total = item\.id \* )\d+( \+ item\.name\.length;)")
FIRST = 100
STAGE = re.compile(r"^ *([0-9.]+) ms  (\S.*)$")
COMPILED = re.compile(r"^(\d+) of (\d+) objects compiled")

# The most that the median of a stage may take, in milliseconds, with the criterion that says so.
LIMITS = {
    ("shared", "build"): (300, "018 SC-001, without the start of the program"),
    ("leaf", "build"): (300, "018 SC-001, without the start of the program"),
    ("shared", "analysis"): (200, "008 SC-004"),
    ("shared", "lowering"): (100, "009 plan"),
    ("shared", "link"): (80, "013 SC-004"),
}


def build(command: list[str], project: pathlib.Path) -> dict[str, float]:
    """The milliseconds of a build and of each of its stages, and the objects that it compiled."""
    start = time.perf_counter()
    ran = subprocess.run(command, cwd=project, capture_output=True, text=True, check=False)
    whole = (time.perf_counter() - start) * 1000
    if ran.returncode != 0:
        sys.exit(f"rebuild: rt build ended with {ran.returncode}\n{ran.stderr}")
    lines = ran.stderr.splitlines()
    stages = {found[2]: float(found[1]) for found in map(STAGE.match, lines) if found}
    compiled = {"compiled": float(found[1]) for found in map(COMPILED.match, lines) if found}
    return {"build": whole} | stages | compiled


def change(file: pathlib.Path, number: int) -> None:
    text, count = BODY.subn(rf"\g<1>{FIRST + number}\g<2>", file.read_text(encoding="utf-8"), count=1)
    if count != 1:
        sys.exit(f"rebuild: {file} has no function to change")
    file.write_text(text, encoding="utf-8")


def spread(rounds: list[dict[str, float]]) -> dict[str, dict[str, float]]:
    """The median, the least and the most of each stage."""
    values = {stage: [times.get(stage, 0.0) for times in rounds] for stage in rounds[0]}
    return {
        stage: {"median": round(statistics.median(all), 1), "min": round(min(all), 1), "max": round(max(all), 1)}
        for stage, all in values.items()
    }


def measured(command: list[str], project: pathlib.Path) -> dict[str, object]:
    """The builds of a project, by kind."""
    rounds: dict[str, list[dict[str, float]]] = {"first": [build(command, project)], "same": []}
    rounds |= {kind: [] for kind in MODULES}
    loads = [os.getloadavg()[0]]
    # The first of each kind reads files that are not in memory yet.
    for number in range(ROUNDS + 1):
        rounds["same"].append(build(command, project))
        for kind, module in MODULES.items():
            change(project / module, number)
            rounds[kind].append(build(command, project))
        loads.append(os.getloadavg()[0])
    for kind in ("same", *MODULES):
        rounds[kind] = rounds[kind][1:]
    sources = [path for path in (project / "src").rglob("*") if path.suffix in {".ts", ".tsx"}]
    return {
        "modules": len(sources),
        "load": {"min": round(min(loads), 1), "max": round(max(loads), 1)},
        "ms": {kind: spread(made) for kind, made in rounds.items()},
    }


def main() -> None:
    arguments = argparse.ArgumentParser()
    arguments.add_argument("--target")
    arguments.add_argument("rt", type=pathlib.Path)
    arguments.add_argument("projects", type=pathlib.Path, nargs="+")
    given = arguments.parse_args()
    command = [str(given.rt.resolve()), "build", "--timings", "--jobs", JOBS]
    command += ["--target", given.target] if given.target else []
    projects = {project.name: measured(command, project) for project in given.projects}
    result = {
        "scenario": "rebuild",
        "machine": {
            "cpus": os.cpu_count(),
            "jobs": int(JOBS),
            "arch": platform.machine(),
            "system": f"{platform.system()} {platform.release()}",
        },
        "projects": projects,
    }
    results = pathlib.Path("bench/results")
    results.mkdir(parents=True, exist_ok=True)
    file = results / f"{datetime.date.today()}-rebuild.json"
    file.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    for name, project in projects.items():
        for kind, stages in project["ms"].items():
            told = ", ".join(f"{stage} {times['median']}" for stage, times in stages.items() if " " not in stage)
            print(f"rebuild: {name}, {kind}: {told}")
    failed = False
    for (kind, stage), (limit, criterion) in LIMITS.items():
        times = projects[given.projects[0].name]["ms"][kind]
        if stage not in times:
            sys.exit(f"rebuild: `rt build --timings` tells no {stage}")
        value = times[stage]["median"]
        failed |= value >= limit
        print(f"rebuild: {kind}, {stage}: {value} ms of {limit} ({criterion})")
    print(f"rebuild: {file}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
