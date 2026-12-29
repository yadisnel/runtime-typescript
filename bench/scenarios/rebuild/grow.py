"""Writes a project made of copies of examples/modules-200, to see how a build grows with its modules.

Usage: grow.py <modules-200> <copies> <project>

The first copy is the example. Each other one has its library modules in `src/part<n>/`, its routes in
`src/routes/part<n>/` and its own `main.ts`, which the one of the project imports.
"""

import pathlib
import re
import shutil
import sys

LIBRARY = re.compile(r'"((?:\.\./)+)lib/')


def add(project: pathlib.Path, example: pathlib.Path, number: int) -> None:
    """Adds the copy `number` of the modules of the example."""
    part, sources = f"part{number}", example / "src"
    shutil.copytree(sources / "lib", project / "src" / part / "lib")
    for route in (path for path in sorted((sources / "routes").rglob("*")) if path.is_file()):
        copy = project / "src/routes" / part / route.relative_to(sources / "routes")
        copy.parent.mkdir(parents=True, exist_ok=True)
        text = route.read_text(encoding="utf-8")
        copy.write_text(LIBRARY.sub(rf'"../\g<1>{part}/lib/', text), encoding="utf-8")
    main = (sources / "main.ts").read_text(encoding="utf-8")
    (project / "src" / part / "main.ts").write_text(
        main.replace("const total =", "export const total ="), encoding="utf-8"
    )


def main() -> None:
    example, copies, project = pathlib.Path(sys.argv[1]), int(sys.argv[2]), pathlib.Path(sys.argv[3])
    shutil.rmtree(project, ignore_errors=True)
    shutil.copytree(example, project)
    others = range(2, copies + 1)
    for number in others:
        add(project, example, number)
    entry = project / "src/main.ts"
    imports = "".join(f'import {{ total as total{number} }} from "./part{number}/main";\n' for number in others)
    prints = "".join(f"console.log(`part {number}: ${{total{number}}}`);\n" for number in others)
    entry.write_text(imports + entry.read_text(encoding="utf-8") + prints, encoding="utf-8")


if __name__ == "__main__":
    main()
