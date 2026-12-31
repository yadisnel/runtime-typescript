"""Exports from `rt:http` of a toolchain what its router finds a route with, which no program can import.

Usage: expose.py <toolchain>/std/http/mod.ts
"""

import pathlib
import sys

EXPORT = 'export { find, type Place, segmentsOf } from "../web/router.ts";\n'


def expose(index: pathlib.Path) -> None:
    text = index.read_text(encoding="utf-8")
    if EXPORT not in text:
        index.write_text(text + EXPORT, encoding="utf-8")


if __name__ == "__main__":
    expose(pathlib.Path(sys.argv[1]))
