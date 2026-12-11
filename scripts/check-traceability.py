"""Traceability check of the rt specifications.

The header of every spec.md states its status: `specified`, `planned`, `in progress` or `closed`. A specification in
the first state only has its spec.md; from `planned` on the folder is complete.

For every specs/NNN-name/ folder it checks that:
- spec.md exists, states a valid status and defines no requirement twice;
- requirements (FR-NNN) and success criteria (SC-NNN) are numbered without gaps, from 001;
- from `planned` on, the Spec Kit artifacts exist (plan, research, data model, quickstart, tasks and at least one
  contract);
- every requirement and criterion of spec.md is cited by at least one task;
- every task cites at least one requirement or criterion, and only ones defined in its spec;
- task ids are unique and consecutive (T001, T002, ...);
- no artifact carries a placeholder or deferral marker outside inline code.

Exit status 0 when everything holds, 1 otherwise. Run it through scripts/check-traceability.sh.
"""

import pathlib
import re
import sys

REQUIRED_FILES = ("plan.md", "research.md", "data-model.md", "quickstart.md", "tasks.md")
STATUS_SPECIFIED = "specified"
STATUSES = (STATUS_SPECIFIED, "planned", "in progress", "closed")
STATUS_LINE = re.compile(r"\*\*Status\*\*:\s*([a-z ]+?)\s*(?:·|\(|$)", re.M)
DEFINED_ID = re.compile(r"\*\*((?:FR|SC)-\d{3})\*\*")
CITED_ID = re.compile(r"\b((?:FR|SC)-\d{3})\b")
TASK_LINE = re.compile(r"^- \[[ xX]\] (T\d{3})\b(.*)$")
# Inline code names a marker (a lint rule that reports `TODO` comments) without being one.
INLINE_CODE = re.compile(r"`[^`\n]*`")
FORBIDDEN = re.compile(
    r"NEEDS CLARIFICATION|\bTODO\b|\bTBD\b|\bFIXME\b|\[FEATURE|\[DATE\]|(?i:for later|out of scope for now|to be decided|to be defined)"
)


def numbering_errors(name: str, defined: list[str], prefix: str) -> list[str]:
    numbers = sorted({int(i[3:]) for i in defined if i.startswith(prefix)})
    expected = list(range(1, len(numbers) + 1))
    if numbers != expected:
        missing = sorted(set(expected) - set(numbers))
        return [f"{name}: {prefix} ids are not consecutive from 001 (gap near {missing[:3] or numbers[-1:]})"]
    return []


def check_feature(feature: pathlib.Path) -> list[str]:
    errors: list[str] = []
    name = feature.name
    spec = feature / "spec.md"
    if not spec.is_file():
        return [f"{name}: missing spec.md"]
    spec_text = spec.read_text(encoding="utf-8")
    match = STATUS_LINE.search(spec_text)
    status = match.group(1).strip() if match else ""
    if status not in STATUSES:
        return [f"{name}: spec.md states no valid status ({', '.join(STATUSES)})"]

    defined = DEFINED_ID.findall(spec_text)
    for dup in sorted({i for i in defined if defined.count(i) > 1}):
        errors.append(f"{name}: {dup} defined more than once in spec.md")
    defined_set = set(defined)
    if not defined_set:
        errors.append(f"{name}: spec.md defines no requirement")
    errors.extend(numbering_errors(name, defined, "FR-"))
    errors.extend(numbering_errors(name, defined, "SC-"))

    if status == STATUS_SPECIFIED:
        return errors + forbidden_markers(feature)

    for required in REQUIRED_FILES:
        if not (feature / required).is_file():
            errors.append(f"{name}: missing {required}")
    contracts = feature / "contracts"
    if not contracts.is_dir() or not any(contracts.glob("*.md")):
        errors.append(f"{name}: contracts/ has no contract")
    if errors:
        return errors

    cited: set[str] = set()
    expected = 1
    seen: set[str] = set()
    for line_no, line in enumerate((feature / "tasks.md").read_text(encoding="utf-8").splitlines(), start=1):
        task = TASK_LINE.match(line)
        if not task:
            continue
        task_id, rest = task.groups()
        if task_id in seen:
            errors.append(f"{name}: tasks.md:{line_no} repeats {task_id}")
        seen.add(task_id)
        number = int(task_id[1:])
        if number != expected:
            errors.append(f"{name}: tasks.md:{line_no} {task_id} out of sequence, expected T{expected:03d}")
        expected = number + 1
        ids = set(CITED_ID.findall(rest))
        if not ids:
            errors.append(f"{name}: tasks.md:{line_no} {task_id} cites no FR or SC")
        for unknown in sorted(ids - defined_set):
            errors.append(f"{name}: tasks.md:{line_no} {task_id} cites {unknown}, not defined in spec.md")
        cited |= ids

    if not seen:
        errors.append(f"{name}: tasks.md has no tasks")
    for orphan in sorted(defined_set - cited):
        errors.append(f"{name}: {orphan} is not covered by any task")
    return errors + forbidden_markers(feature)


def forbidden_markers(feature: pathlib.Path) -> list[str]:
    errors: list[str] = []
    for artifact in sorted(feature.rglob("*.md")):
        for line_no, line in enumerate(artifact.read_text(encoding="utf-8").splitlines(), start=1):
            if FORBIDDEN.search(INLINE_CODE.sub("", line)):
                errors.append(f"{feature.name}: {artifact.relative_to(feature)}:{line_no} has a placeholder or deferral marker")
    return errors


def main() -> int:
    root = pathlib.Path(__file__).resolve().parent.parent
    features = sorted(p for p in (root / "specs").iterdir() if p.is_dir() and re.match(r"\d{3}-", p.name))
    if not features:
        print("no specifications found under specs/")
        return 1
    errors: list[str] = []
    totals = {"features": 0, "requirements": 0, "tasks": 0}
    for number, feature in enumerate(features, start=1):
        if int(feature.name[:3]) != number:
            errors.append(f"{feature.name}: specification numbers are not consecutive, expected {number:03d}")
        errors.extend(check_feature(feature))
        totals["features"] += 1
        spec, tasks = feature / "spec.md", feature / "tasks.md"
        if spec.is_file():
            totals["requirements"] += len(set(DEFINED_ID.findall(spec.read_text(encoding="utf-8"))))
        if tasks.is_file():
            totals["tasks"] += sum(1 for line in tasks.read_text(encoding="utf-8").splitlines() if TASK_LINE.match(line))
    for error in errors:
        print(error)
    print(f"{totals['features']} specifications, {totals['requirements']} requirements and criteria, {totals['tasks']} tasks")
    print("OK" if not errors else f"{len(errors)} problems")
    return 0 if not errors else 1


if __name__ == "__main__":
    sys.exit(main())
