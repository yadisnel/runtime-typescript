"""Compares the medians of a micro-benchmark with its limit, writes them down and fails when it is not met.

Usage: judge.py <name> <rt.json> [<other.json>…], where the others are of Node, of React, of Rust, of OpenSSL, of the engine
or of the tools of a service.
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
# The nanoseconds that a call may take. Those of a text are of each of its bytes: 1 is 1 GB/s.
CALLS = {
    "url": 300.0,
    "cache": 30.0,
    "regex": 1.0,
    "format": 200.0,
    "base64": 0.25,
    "httpDate": 20.0,
    "day": 200.0,
    "tryParse": 5.0,
    "log": 1.0,
    "message": 150.0,
    "counter": 3.0,
    "session": 2_000.0,
    "config": 1_000_000.0,
}
SPAN = 200.0
TRIP = 2_000.0
BROADCAST = 10_000.0
# The cores that the limit of a broadcast is for.
CORES = 16
MEBIBYTE = 1024 * 1024
CSV_MEBIBYTES = 32.0
# The routes that the limit of a route is for, and its nanoseconds.
ROUTES = 1_000
ROUTE = 50.0
# The series of `crypto` that a program in Rust has too.
CIPHERS = ("sha256", "gcm", "chacha")


def median(times: dict, series: str) -> float:
    return statistics.median(times[series][WARM_UP:])


def spread(times: list[float]) -> float:
    kept = times[WARM_UP:]
    return (max(kept) - min(kept)) / statistics.median(kept)


def ratio(times: dict, one: str, other: str) -> float:
    return median(times, one) / median(times, other)


def ratio_between(rt: dict, other: dict, series: str, its_series: str) -> float:
    return median(rt, series) / median(other, its_series)


def plain(html: str) -> str:
    """A page without what React adds to it: a comment between two texts and the end of an element without content."""
    return html.replace("<!-- -->", "").replace("/>", ">")


def measures(name: str, rt: dict, other: dict | None) -> list[tuple[str, float, float]]:
    """What was measured, its value and the most that it may be."""
    if name == "exceptions":
        cost = median(rt, "thrown") * MICROSECONDS_OF_A_MILLISECOND / THROWS
        return [("inside / plain", ratio(rt, "inside", "plain"), 1.01), ("microseconds of a throw", cost, 2.0)]
    if name == "chains":
        return [("chain / loop", ratio(rt, "chain", "loop"), 1.05)]
    if name == "hashmap":
        return [("generic / by hand", ratio(rt, "generic", "byHand"), 1.02)]
    if name == "json" and other is not None:
        if rt["length"] != other["length"]:
            sys.exit(f"micro: the texts have {rt['length']} and {other['length']} characters")
        return [("rt / node", median(rt, "stringify") / median(other, "stringify"), 1 / 3)]
    if name == "render" and other is not None:
        if plain(rt["html"]) != plain(other["html"]):
            sys.exit("micro: the two pages are not the same")
        return [("rt / React", median(rt, "render") / median(other, "render"), 1 / 5)]
    if name == "services" and other is not None:
        return [
            ("gets of redis-benchmark / of rt", median(other, "get") / median(rt, "get"), 1 / 0.9),
            ("upload of rt / of aws s3 cp", median(rt, "upload") / median(other, "upload"), 1.1),
            ("milliseconds of 1,000 emails", median(rt, "mails"), 5_000.0),
            ("milliseconds of a message to two more processes", median(rt, "broadcast"), 1.0),
        ]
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
    if name == "calls" and other is not None:
        return [
            *((f"nanoseconds of {series}", median(rt, series), limit) for series, limit in CALLS.items()),
            ("nanoseconds of a span", median(rt, "span") - median(rt, "awaited"), SPAN),
            ("tryParse / thrown", median(rt, "tryParse") / median(rt, "thrown"), 1 / 100),
            ("sum of i32 / of number", median(rt, "i32Sum") / median(rt, "numberSum"), 1 / 4),
            ("map of rt / of node", median(rt, "map") / median(other, "map"), 1 / 2),
        ]
    if name == "crypto" and other is not None:
        # What a byte takes: at 95 % of the speed of the library in Rust, and at 80 % of that of OpenSSL.
        return [
            *((f"{series} of rt / of Rust", ratio_between(rt, other, series, series), 1 / 0.95) for series in CIPHERS),
            *(
                (f"{series} of rt / of OpenSSL", ratio_between(rt, other, series, f"openssl_{series}"), 1 / 0.8)
                for series in ("sha256", "gcm")
            ),
        ]
    if name == "echo" and other is not None:
        # At 90 % of the speed of the engine.
        work = [("a byte of a stream", "stream"), ("a message", "message")]
        return [
            (f"{what} of rt / of the engine", ratio_between(rt, other, series, series), 1 / 0.9)
            for what, series in work
        ]
    if name == "cores":
        if rt["cores"] != CORES:
            sys.exit(f"micro: the limits of cores are for {CORES}, and it ran on {rt['cores']}")
        return [
            ("nanoseconds of a round trip", median(rt, "trip"), TRIP),
            ("nanoseconds of a broadcast", median(rt, "broadcast"), BROADCAST),
        ]
    if name == "routes":
        if rt["routes"] != ROUTES:
            sys.exit(f"micro: the limit is of {ROUTES:,} routes, and the program has {rt['routes']}")
        return [("nanoseconds to find a route", median(rt, "find"), ROUTE)]
    if name == "reads" and other is not None:
        return [
            ("u32le of rt / of Rust", median(rt, "u32le") / median(other, "u32le"), 1.2),
            ("nanoseconds of a byte of a file", median(rt, "file"), 1 / 4),
            ("MiB that a CSV of 1 GB takes", rt["grown"] / MEBIBYTE, CSV_MEBIBYTES),
        ]
    sys.exit(f"micro: no limit for {name}")


def main() -> None:
    name = sys.argv[1]
    given = [json.loads(pathlib.Path(path).read_text(encoding="utf-8")) for path in sys.argv[2:]]
    others = {series: times for one in given[1:] for series, times in one.items()}
    found = measures(name, given[0], others or None)
    results = pathlib.Path("bench/results")
    results.mkdir(parents=True, exist_ok=True)
    result = {
        "scenario": f"micro-{name}",
        "machine": {"arch": platform.machine(), "kernel": platform.release()},
        "rounds": [{key: value for key, value in one.items() if key != "html"} for one in given],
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
