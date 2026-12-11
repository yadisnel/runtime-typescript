"""API inventory check of the rt specifications.

Every API contract is a file specs/NNN-name/contracts/api-*.md. Each public symbol of the contract is a level-3
heading whose text is the symbol in backticks, for example

    ### `HashMap.prototype.get`

This check verifies, for every contract, that:
- every symbol heading is followed by a fenced code block with its signature before the next heading;
- every symbol is named, in backticks, by at least one task of the specification's tasks.md (the whole dotted name, or
  the part after the last dot together with the owner before it, e.g. `HashMap.get`);
- no symbol is declared twice in the same specification.

It prints the number of contracts and symbols, and `OK` when everything holds. Exit status 0 or 1.
"""

import pathlib
import re
import sys

SYMBOL = re.compile(r"^### `([^`]+)`\s*$")
HEADING = re.compile(r"^#{1,3} ")
FENCE = re.compile(r"^```")
CODE = re.compile(r"`([^`]+)`")


def names_for(symbol: str) -> set[str]:
    parts = symbol.replace(".prototype.", ".").split(".")
    names = {symbol, symbol.replace(".prototype.", ".")}
    if len(parts) >= 2:
        names.add(".".join(parts[-2:]))
    return names


def check(feature: pathlib.Path) -> tuple[list[str], int, int]:
    errors: list[str] = []
    contracts = sorted((feature / "contracts").glob("api-*.md")) if (feature / "contracts").is_dir() else []
    if not contracts:
        return errors, 0, 0
    tasks_path = feature / "tasks.md"
    task_text = tasks_path.read_text(encoding="utf-8") if tasks_path.is_file() else ""
    cited = set(CODE.findall(task_text))
    seen: dict[str, str] = {}
    count = 0
    for contract in contracts:
        lines = contract.read_text(encoding="utf-8").splitlines()
        for index, line in enumerate(lines):
            match = SYMBOL.match(line)
            if not match:
                continue
            count += 1
            symbol = match.group(1)
            where = f"{feature.name}/contracts/{contract.name}:{index + 1}"
            if symbol in seen:
                errors.append(f"{where}: {symbol} already declared at {seen[symbol]}")
            seen[symbol] = where
            has_signature = False
            for following in lines[index + 1:]:
                if HEADING.match(following):
                    break
                if FENCE.match(following):
                    has_signature = True
                    break
            if not has_signature:
                errors.append(f"{where}: {symbol} has no signature block")
            if not names_for(symbol) & cited:
                errors.append(f"{where}: {symbol} is not named by any task of tasks.md")
    return errors, len(contracts), count


def main() -> int:
    root = pathlib.Path(__file__).resolve().parent.parent
    errors: list[str] = []
    contracts = symbols = 0
    for feature in sorted(p for p in (root / "specs").iterdir() if p.is_dir() and re.match(r"\d{3}-", p.name)):
        found, c, s = check(feature)
        errors.extend(found)
        contracts += c
        symbols += s
    for error in errors:
        print(error)
    print(f"{contracts} API contracts, {symbols} public symbols")
    print("OK" if not errors else f"{len(errors)} problems")
    return 0 if not errors else 1


if __name__ == "__main__":
    sys.exit(main())
