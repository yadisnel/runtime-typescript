"""Compares the medians of a micro-benchmark with its limit, writes them down and fails when it is not met.

Usage: judge.py <name> <rt.json> [<node.json>]
"""

import datetime
import json
import pathlib
import platform
import statistics
import sys

# The first round of each series warms the caches up.
WARM_UP = 1
THROWS = 1_000_000
VALIDATIONS = 1_000_000
MICROSECONDS_OF_A_MILLISECOND = 1_000
NANOSECONDS_OF_A_MILLISECOND = 1_000_000


def median(times: dict, series: str) -> float:
    return statistics.median(times[series][WARM_UP:])


def spread(times: list[float]) -> float:
    kept = times[WARM_UP:]
    return (max(kept) - min(kept)) / statistics.median(kept)


def ratio(times: dict, one: str, other: str) -> float:
    return median(times, one) / median(times, other)


def measures(name: str, rt: dict, node: dict | None) -> list[tuple[str, float, float]]:
    """What was measured, its value and the most that it may be."""
    if name == "exceptions":
        cost = median(rt, "thrown") * MICROSECONDS_OF_A_MILLISECOND / THROWS
        return [("inside / plain", ratio(rt, "inside", "plain"), 1.01), ("microseconds of a throw", cost, 2.0)]
    if name == "chains":
        return [("chain / loop", ratio(rt, "chain", "loop"), 1.05)]
    if name == "hashmap":
        return [("generic / by hand", ratio(rt, "generic", "byHand"), 1.02)]
    if name == "json" and node is not None:
        if rt["length"] != node["length"]:
            sys.exit(f"micro: the texts have {rt['length']} and {node['length']} characters")
        return [("rt / node", median(rt, "stringify") / median(node, "stringify"), 1 / 3)]
    if name == "typed-json":
        work = [("read", "parse", 1.0), ("written", "stringify", 1.5)]
        # A nanosecond for each byte is 1 GB/s.
        speeds = [
            (
                f"nanoseconds of a byte {size}",
                median(rt, series) * NANOSECONDS_OF_A_MILLISECOND / rt["times"] / rt[size],
                1 / least,
            )
            for size, series, least in work
        ]
        message = median(rt, "message") * NANOSECONDS_OF_A_MILLISECOND / rt["messages"]
        return [*speeds, ("nanoseconds of the message", message, 50.0)]
    if name == "validate":
        cost = median(rt, "validate") * NANOSECONDS_OF_A_MILLISECOND / VALIDATIONS
        return [("nanoseconds of a validation", cost, 100.0)]
    sys.exit(f"micro: no limit for {name}")


def main() -> None:
    name = sys.argv[1]
    given = [json.loads(pathlib.Path(path).read_text(encoding="utf-8")) for path in sys.argv[2:]]
    found = measures(name, given[0], given[1] if len(given) > 1 else None)
    results = pathlib.Path("bench/results")
    results.mkdir(parents=True, exist_ok=True)
    result = {
        "scenario": f"micro-{name}",
        "machine": {"arch": platform.machine(), "kernel": platform.release()},
        "rounds": given,
        "spread": {
            series: round(spread(times), 4) for series, times in given[0].items() if isinstance(times, list)
        },
        "measures": [{"what": what, "value": round(value, 4), "limit": round(limit, 4)} for what, value, limit in found],
    }
    file = results / f"{datetime.date.today()}-micro-{name}.json"
    file.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    for what, value, limit in found:
        print(f"{name}: {what} is {value:.3f}, at most {limit:.3f} -> {file}")
    if any(value > limit for _, value, limit in found):
        sys.exit(1)


if __name__ == "__main__":
    main()
