"""The arguments of `bench/run.sh`."""

import argparse
import pathlib

import scenarios

WHOLE = 100
# With fewer rounds the spread says nothing of the machine.
LEAST_ROUNDS = 3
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
    parser.add_argument("--rounds", type=positive, default=LEAST_ROUNDS)
    parser.add_argument("--cores", type=positive, help="the cores of the server; by default, half of the machine")
    parser.add_argument("--targets", type=targets, default=TARGETS)
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("bench/results"))
    ways = parser.add_mutually_exclusive_group()
    ways.add_argument("--smoke", action="store_true", help="runs everything for a moment, and measures nothing")
    ways.add_argument("--slowed", type=percent, default=0, help="stops the server this part of the time, in percent")
    ways.add_argument("--keep", action="store_true", help="makes the result the baseline of this machine")
    ways.add_argument("--prove", action="store_true", help="tests that the gate finds a server that is slower")
    asked = parser.parse_args(given)
    if (asked.slowed or asked.keep or asked.prove) and asked.scenario != "reference":
        parser.error("--slowed, --keep and --prove are for the scenario reference")
    if asked.scenario == "reference" and asked.rounds < LEAST_ROUNDS:
        parser.error(f"the scenario reference needs at least {LEAST_ROUNDS} rounds")
    return asked
