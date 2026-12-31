"""What each scenario has to reach, and whether a result does."""

import dataclasses


@dataclasses.dataclass(frozen=True)
class Goal:
    """The number that a metric of `program` has to stay under, or to reach. With `other`, a part of what that program
    has in the metric; with `metric`, a multiple of another metric of the same program."""

    ending: str
    limit: float
    program: str = "rt"
    at_least: bool = False
    other: str | None = None
    metric: str | None = None


# The same order as axum: a tenth of what it serves at least.
AS_AXUM = Goal("requests_per_second", 0.1, at_least=True, other="axum")
GOALS = {
    "plaintext": AS_AXUM,
    "json": AS_AXUM,
    "db": AS_AXUM,
    "latency": Goal("p99.9_ms", 2, metric="p50_ms"),
    "startup": Goal("startup_ms", 50),
    "size": Goal("executable MB", 20, program="fullstack"),
    "slow-clients": Goal("bytes for each request", 8192),
    "dev-cycle": Goal("save_to_answer_ms", 300, program="modules-200"),
    "client": Goal("requests_per_second", 0.9, program="rt client", at_least=True, other="reqwest"),
    "profile": Goal(
        "profiled requests_per_second", 0.98, program="rt profiled", at_least=True, metric="idle requests_per_second"
    ),
    "log": Goal("logged requests_per_second", 0.95, "limits", at_least=True, metric="plaintext requests_per_second"),
    "still": Goal("p99_ms", 1, "limits"),
    "image": Goal("p99_ms", 1, "limits"),
    # What a query from an island takes over the time of its function.
    "query": Goal("added_ms", 0.1, "limits"),
    "holes": Goal("first byte p99_ms", 2, "limits"),
    "shell": Goal("p99_ms", 5, "fullstack server"),
    "reads": Goal("p99_ms", 2, "limits"),
    "floods": Goal(
        "flooded requests_per_second", 0.9, "limits", at_least=True, metric="alone requests_per_second"
    ),
    "grade": Goal("score", 100, "fullstack server", at_least=True),
    # A million WebSockets that say nothing in 4 GiB, and a message to 10,000 of them in 5 ms.
    "sockets": (Goal("bytes for each socket", 4 * 2**30 / 1_000_000, "limits"), Goal("publish_ms", 5, "limits")),
    "release": Goal("requests_per_second", 1.3, at_least=True, other="rt development"),
    "command": Goal("command_ms", 20, "rt command"),
    "prepare": Goal("prepare_ms", 5000, "rt sql"),
    "locales": Goal(" KiB", 400, "locales"),
    "tools": (
        Goal("lint_ms", 300, "rt tools"),
        Goal("boundaries_ms", 300, "rt tools"),
        Goal("suite_ms", 2_000, "rt tools"),
        Goal("pages_ms", 10_000, "rt tools"),
        Goal("doc_ms", 10_000, "rt tools"),
    ),
    "resolver": Goal("resolve_ms", 200, "resolver"),
}


def compared(goal: Goal, name: str, targets: dict) -> tuple[float | None, str]:
    """The number that the metric `name` has to keep to, and what it is. None when the result does not have it."""
    if goal.other is not None:
        found = targets.get(goal.other, {"metrics": {}})["metrics"].get(name)
        what = f"{goal.limit:g} of {goal.other}"
    elif goal.metric is not None:
        found = targets[goal.program]["metrics"].get(name.removesuffix(goal.ending) + goal.metric)
        what = f"{goal.limit:g} times {goal.metric}"
    else:
        return goal.limit, f"{goal.limit:g}"
    return (None if found is None else found["mean"] * goal.limit), what


def lines(result: dict) -> list[str]:
    """A line for each metric with a goal: what it has to be and whether it is."""
    own = GOALS.get(result["scenario"], ())
    return [line for goal in (own if isinstance(own, tuple) else (own,)) for line in lines_of(goal, result["targets"])]


def lines_of(goal: Goal, targets: dict) -> list[str]:
    if goal.program not in targets:
        return []
    found = []
    for name, numbers in targets[goal.program]["metrics"].items():
        if not name.endswith(goal.ending):
            continue
        limit, what = compared(goal, name, targets)
        asked = f"- {name} of {goal.program}: {'at least' if goal.at_least else 'under'} {what}"
        if limit is None:
            found.append(f"{asked}, not compared")
            continue
        is_met = numbers["mean"] >= limit if goal.at_least else numbers["mean"] < limit
        found.append(f"{asked}, {'met' if is_met else 'not met'}")
    return found
