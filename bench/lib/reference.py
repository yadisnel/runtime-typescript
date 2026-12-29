"""The gate of the hot path (057 FR-005): the numbers of this build next to those of the stored baseline."""

# How much worse than the baseline a metric may be.
MOST = 0.10
HIGHER_IS_BETTER = {"requests_per_second"}


def loss(name: str, before: float, after: float) -> float:
    """How much worse `after` is, as a part of `before`; less than zero when it is better."""
    change = (after - before) / before
    return -change if name.rsplit(" ", 1)[-1] in HIGHER_IS_BETTER else change


def problem(name: str, before: dict, after: dict | None) -> str | None:
    """What is wrong with a metric, which `before` and `after` give as `stats.summary`."""
    if after is None:
        return f"{name}: not measured"
    spread = max(before["spread"], after["spread"])
    lost = loss(name, before["mean"], after["mean"])
    numbers = f"{after['mean']:.3f} against {before['mean']:.3f}"
    if lost > MOST and lost > spread:
        return f"{name}: {numbers}, {lost * 100:.1f} % worse"
    if spread > MOST:
        return f"{name}: {numbers}, but the rounds vary {spread * 100:.1f} %: repeat it on an idle machine"
    return None


def problems(before: dict, after: dict) -> list[str]:
    """What is wrong with this build. Rounds that vary more than the limit cannot say that it is right."""
    found = (problem(name, numbers, after.get(name)) for name, numbers in before.items())
    return [text for text in found if text is not None]
