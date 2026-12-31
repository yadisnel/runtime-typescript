"""What the load generators write, as numbers. A load with an error is no measure: it raises `FailedLoad`."""

import json
import re

PERCENTILES = ("p50", "p99", "p99.9", "p99.99")
MILLISECONDS = 1000.0
# At the end of its time oha leaves the requests that wait for their answer, which is no error of the server.
LEFT_AT_THE_END = "aborted due to deadline"
OK = "200"


class FailedLoad(Exception):
    """A load whose numbers say nothing of the server."""


def of_wrk(text: str) -> dict:
    """The output of `wrk`."""
    wrong = re.search(r"^\s*((?:Non-2xx or 3xx responses|Socket errors): .*)$", text, re.MULTILINE)
    if wrong:
        raise FailedLoad(wrong.group(1))
    rate = re.search(r"^Requests/sec:\s*([\d.]+)", text, re.MULTILINE)
    if rate is None:
        raise FailedLoad(f"no result in: {text.strip()}")
    return {"requests_per_second": float(rate.group(1))}


def of_h2load(text: str) -> dict:
    """The output of `h2load`."""
    counts = re.search(r"^requests: .* (\d+) failed, (\d+) errored, (\d+) timeout$", text, re.MULTILINE)
    statuses = re.search(r"^status codes: (\d+) 2xx, (\d+) 3xx, (\d+) 4xx, (\d+) 5xx$", text, re.MULTILINE)
    rate = re.search(r"^finished in [^,]+, ([\d.]+) req/s", text, re.MULTILINE)
    if counts is None or statuses is None or rate is None:
        raise FailedLoad(f"no result in: {text.strip()}")
    if any(map(int, counts.groups())) or any(map(int, statuses.groups()[1:])):
        raise FailedLoad(f"{counts.group()}; {statuses.group()}")
    if int(statuses.group(1)) == 0:
        raise FailedLoad("no answer")
    return {"requests_per_second": float(rate.group(1))}


def of_oha(text: str) -> dict:
    """The output of `oha --output-format json`."""
    given = checked(text)
    return {"requests_per_second": given["summary"]["requestsPerSec"]} | milliseconds(given["latencyPercentiles"])


def first_bytes(text: str) -> dict:
    """The times until the first byte of each answer, in the output of `oha`."""
    return milliseconds(checked(text)["firstBytePercentiles"])


def milliseconds(latencies: dict[str, float]) -> dict[str, float]:
    return {f"{name}_ms": latencies[name] * MILLISECONDS for name in PERCENTILES}


def checked(text: str) -> dict:
    """What `oha` writes, when every answer was right."""
    given = json.loads(text)
    statuses, errors = given["statusCodeDistribution"], given["errorDistribution"]
    wrong = {status: count for status, count in statuses.items() if status != OK}
    wrong |= {error: count for error, count in errors.items() if error != LEFT_AT_THE_END}
    if wrong:
        raise FailedLoad(", ".join(f"{count} of {what}" for what, count in wrong.items()))
    if not statuses:
        raise FailedLoad("no answer")
    return given
