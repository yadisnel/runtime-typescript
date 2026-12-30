"""Adds to `rt:collections` of a toolchain a `StringMap`: the text of `HashMap` and of its table with `string` and `i64`
written in place of their type parameters (008 SC-002). Writes the module of the program that makes one.

Usage: specialize.py <toolchain>/std/collections <project>/src/by_hand.ts
"""

import pathlib
import re
import sys


BY_HAND = """import { StringMap } from "rt:collections";

export function stringMap(): StringMap {
  return new StringMap();
}
"""


def replaced(text: str, changes: list[tuple[str, str]]) -> str:
    for before, after in changes:
        if before not in text:
            sys.exit(f"specialize: the library no longer has {before!r}")
        text = text.replace(before, after)
    return text


def main() -> None:
    library = pathlib.Path(sys.argv[1])
    structures = library / "structures"
    table = (structures / "table.ts").read_text(encoding="utf-8")
    table = table[: table.index("/** What `read` gives for each place")]
    table = replaced(table, [("class Table<K>", "class StringTable")])
    # The iterators stay the ones of the library: no round uses them.
    by_map = replaced(
        (structures / "hashmap.ts").read_text(encoding="utf-8"),
        [
            ("class HashMap<K, V> extends Table<K>", "class StringMap extends StringTable"),
            ("withCapacity<K, V>", "withCapacity"),
            ("HashMap<K, V>", "StringMap"),
            ("import { FromLast, Table }", 'import { StringTable } from "./string_table.ts";\nimport { FromLast }'),
        ],
    )
    for name, text in (("string_table.ts", table), ("string_map.ts", by_map)):
        text = re.sub(r"\bK\b", "string", text)
        (structures / name).write_text(re.sub(r"\bV\b", "i64", text), encoding="utf-8")
    index = library / "mod.ts"
    export = 'export { StringMap } from "./structures/string_map.ts";\n'
    if export not in index.read_text(encoding="utf-8"):
        with index.open("a", encoding="utf-8") as file:
            file.write(export)
    pathlib.Path(sys.argv[2]).write_text(BY_HAND, encoding="utf-8")


if __name__ == "__main__":
    main()
