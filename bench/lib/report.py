"""The results: a file for each run, and the table of `bench/README.md` that comes from all of them."""

import json
import pathlib

import goals
import options

BEGIN = "<!-- results: written by `bench/run.sh --table`, from bench/results -->"
END = "<!-- end of the results -->"
NOT_RUN = "not run"
THOUSAND = 1000


def write(folder: pathlib.Path, day: str, result: dict) -> pathlib.Path:
    folder.mkdir(parents=True, exist_ok=True)
    slowed = "-slowed" if "slowed" in result else ""
    file = folder / f"{day}-{result['scenario']}{slowed}-{result['machine']['arch']}.json"
    file.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return file


def number(value: float) -> str:
    return f"{value:,.0f}" if value >= THOUSAND else f"{value:.3g}"


def cell(given: dict | None) -> str:
    """A measure with its spread, or why there is none."""
    if given is None:
        return NOT_RUN
    if "reason" in given:
        return given["reason"]
    return f"{number(given['mean'])} ± {given['spread'] * 50:.1f} %"


def rows(result: dict) -> list[str]:
    targets = list(result["targets"])
    names = list(dict.fromkeys(name for target in targets for name in result["targets"][target]["metrics"]))
    lines = [f"| {' | '.join(['metric', *targets])} |", f"| {' | '.join(['---'] * (len(targets) + 1))} |"]
    for name in names:
        cells = [cell(of_target(result["targets"][target], name)) for target in targets]
        lines.append(f"| {' | '.join([name, *cells])} |")
    return lines


def of_target(target: dict, name: str) -> dict | None:
    return {"reason": target["reason"]} if "reason" in target else target["metrics"].get(name)


def is_whole(result: dict) -> bool:
    """Whether each number comes from enough rounds to have a spread."""
    numbers = [metric for own in result["targets"].values() for metric in own["metrics"].values()]
    return all(len(metric["rounds"]) >= options.LEAST_ROUNDS for metric in numbers)


def newest(folder: pathlib.Path) -> list[dict]:
    """The last result of each scenario on each architecture, without those of a server slowed on purpose and those
    of a quick look, with fewer rounds. The files begin with their day."""
    last = {}
    for file in sorted(folder.glob("*.json")):
        result = json.loads(file.read_text(encoding="utf-8"))
        if "targets" in result and "slowed" not in result and is_whole(result):
            last[(result["scenario"], result["machine"]["arch"])] = result
    return [last[key] for key in sorted(last)]


def table(results: list[dict]) -> str:
    parts = []
    for result in results:
        machine = result["machine"]
        where = f"{machine['cpu']}, {machine['cores']} cores, Linux {machine['kernel']}"
        title = f"### {result['scenario']}, {machine['arch']}"
        parts += [title, "", f"{result['day']}. {where}, commit `{result['commit'][:12]}`.", "", *rows(result), ""]
        reached = goals.lines(result)
        parts += [*reached, ""] if reached else []
    return "\n".join(parts)


def update(readme: pathlib.Path, folder: pathlib.Path) -> None:
    """Puts the table between the two marks of the page."""
    text = readme.read_text(encoding="utf-8")
    before, _, rest = text.partition(BEGIN)
    _, _, after = rest.partition(END)
    if not rest or END not in rest:
        raise ValueError(f"{readme} has no marks for the results")
    readme.write_text(f"{before}{BEGIN}\n\n{table(newest(folder))}\n{END}{after}", encoding="utf-8")
