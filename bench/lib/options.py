"""The arguments of `bench/run.sh`."""

import argparse
import pathlib

import scenarios

WHOLE = 100
TARGETS = ("rt", "node", "bun", "axum")


def positive(text: str) -> int:
    number = int(text)
    if number < 1:
        raise argparse.ArgumentTypeError("at least 1")
    return number


def percent(text: str) -> int:
    number = int(text)
    if not 0 < number < WHOLE:
        raise argparse.ArgumentTypeError("from 1 to 99")
    return number


def targets(text: str) -> tuple[str, ...]:
    names = tuple(text.split(","))
    wrong = [name for name in names if name not in TARGETS]
    if wrong or len(set(names)) != len(names):
        raise argparse.ArgumentTypeError(f"each one once, from {','.join(TARGETS)}")
    return names


def read(given: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(prog="bench/run.sh", description="Measures a scenario.")
    parser.add_argument("scenario", choices=sorted(scenarios.ALL))
    parser.add_argument("--rounds", type=positive, default=3)
    parser.add_argument("--cores", type=positive, help="the cores of the server; by default, half of the machine")
    parser.add_argument("--targets", type=targets, default=TARGETS)
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("bench/results"))
    parser.add_argument("--slowed", type=percent, default=0, help="stops the server this part of the time, in percent")
    asked = parser.parse_args(given)
    if asked.slowed and asked.scenario != "reference":
        parser.error("--slowed is for the scenario reference")
    return asked
