"""The numbers of several rounds in one."""

import statistics


def summary(rounds: list[float]) -> dict:
    """The mean of the rounds, and the distance between the best and the worst as a part of it."""
    if not rounds:
        raise ValueError("a series has at least one round")
    mean = statistics.fmean(rounds)
    spread = (max(rounds) - min(rounds)) / mean if mean else 0.0
    return {"mean": mean, "spread": spread, "rounds": list(rounds)}
