"""The test of the gate on a real machine: it has to pass the build that it knows, and to find it when it is slower."""

SAME_RUNS = 3
SLOWED = 15


def problems(measure, compare) -> list[str]:
    """What is wrong with the gate. `measure` runs the reference with the server still for a part of the time, in
    percent, and `compare` gives what the gate finds in a result next to another."""
    baseline = measure(0)
    found = []
    for run in range(1, SAME_RUNS + 1):
        found += [f"run {run} of the same build: {problem}" for problem in compare(baseline, measure(0))]
    slower = compare(baseline, measure(SLOWED))
    # Rounds that vary are a problem too, and say nothing of a slower server.
    if not any(problem.endswith("% worse") for problem in slower):
        found.append(f"the gate does not find a server that stands still {SLOWED} % of the time: {slower}")
    return found
