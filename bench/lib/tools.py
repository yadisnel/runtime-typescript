"""The projects that the commands of rt are measured with, and how long each command takes."""

import pathlib
import re
import shutil
import statistics
import subprocess
import time

import loads
import machine

MODULES = "modules-200"
MEMBERS = 30
SUITE_FILES = 50
TESTS_OF_A_FILE = 20
PAGES = 1_000
WORDS = "The quick brown fox jumps over the *lazy* dog, and `code` goes with a [link](/pages/1). "
# What rt keeps in a project to build it faster.
KEPT = ".rt"
ROOT = """[workspace]
members = ["members/*"]

[workspace.boundaries]
rules = [{ from = "@many/m0", deny = ["members/*"] }]
"""
LAYERS = """
[boundaries]
layers = [{ name = "domain", path = "src/domain/**" }]
rules = [{ from = "domain", allow = ["domain"] }]
"""


def package(folder: pathlib.Path, name: str, more: str = "") -> None:
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "rt.toml").write_text(f"[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{more}", encoding="utf-8")
    (folder / "src").mkdir(exist_ok=True)


def workspace(folder: pathlib.Path) -> None:
    """Members that import those before them, each with a layer that has its rule."""
    folder.mkdir(parents=True)
    (folder / "rt.toml").write_text(ROOT, encoding="utf-8")
    for number in range(MEMBERS):
        others = range(max(0, number - 3), number)
        needs = "".join(f"\"@many/m{other}\" = {{ workspace = true }}\n" for other in others)
        member = folder / "members" / f"m{number}"
        package(member, f"@many/m{number}", f"\n[dependencies]\n{needs}{LAYERS}")
        (member / "src/domain").mkdir()
        (member / "src/domain/value.ts").write_text(f"export const own: number = {number};\n", encoding="utf-8")
        text = "import { own } from \"./domain/value\";\n"
        text += "".join(f"import {{ total as t{other} }} from \"@many/m{other}\";\n" for other in others)
        total = " + ".join(["own", *(f"t{other}" for other in others)])
        (member / "src/mod.ts").write_text(f"{text}\nexport const total: number = {total};\n", encoding="utf-8")


def suite(folder: pathlib.Path) -> None:
    """A project with many small tests."""
    package(folder, "suite")
    (folder / "src/main.ts").write_text("console.log(\"suite\");\n", encoding="utf-8")
    (folder / "tests").mkdir()
    for file in range(SUITE_FILES):
        text = "import { expect, test } from \"rt:test\";\n"
        for number in range(TESTS_OF_A_FILE):
            body = f"  expect({file} + {number}).toBe({file + number});\n"
            text += f"\ntest(\"{file} and {number}\", () => {{\n{body}}});\n"
        (folder / f"tests/file{file}.test.ts").write_text(text, encoding="utf-8")


def pages(folder: pathlib.Path) -> None:
    """A site of Markdown."""
    package(folder, "pages")
    routes = folder / "src/routes/pages"
    routes.mkdir(parents=True)
    text = "".join(f"\n## Part {part}\n\n{WORDS * 5}\n\n- one\n- two\n" for part in range(4))
    for number in range(PAGES):
        head = f"---\ntitle: Page {number}\n---\n\n# Page {number}\n"
        (routes / f"{number}.md").write_text(head + text, encoding="utf-8")


def make(root: pathlib.Path, rt: pathlib.Path, folder: pathlib.Path) -> None:
    """Writes every project in `folder`, new."""
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    shutil.copytree(root / "examples" / MODULES, folder / MODULES, ignore=shutil.ignore_patterns(KEPT, "dist"))
    shutil.copytree(rt.parent.parent / "std", folder / "std")
    workspace(folder / "workspace")
    suite(folder / "suite")
    pages(folder / "pages")


# The metric of each command, its project, its arguments, how many times it runs, whether what rt keeps is removed
# before each one, and what it says when it did the work, with the seconds that it says when they are the ones that count.
COMMANDS = (
    ("lint_ms", MODULES, ("lint",), 7, False, "nothing found"),
    ("boundaries_ms", "workspace", ("check", "--boundaries"), 7, False, "no errors"),
    ("suite_ms", "suite", ("test",), 5, False, rf"{SUITE_FILES * TESTS_OF_A_FILE} passed, 0 failed in ([\d.]+) s"),
    ("pages_ms", "pages", ("build",), 3, True, ""),
    ("doc_ms", "std", ("doc",), 3, True, "documentation of"),
)


def once(command: list[str], said: str) -> float:
    begin = time.monotonic()
    ran = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
    taken = (time.monotonic() - begin) * 1000
    if ran.returncode != 0:
        raise loads.FailedLoad(f"rt {command[-1]} ended with {ran.returncode}: {ran.stdout[-500:]}")
    found = re.search(said, ran.stdout)
    if found is None:
        raise loads.FailedLoad(f"rt {command[-1]} does not say {said!r}: {ran.stdout[-500:]}")
    return float(found.group(1)) * 1000 if found.groups() else taken


def times(rt: str, folder: pathlib.Path, cpus: list[int], repeats: int | None = None) -> dict[str, float]:
    """The median of each command. One that may use what rt keeps runs once before."""
    found = {}
    for metric, project, arguments, usual, is_new, said in COMMANDS:
        command = ["taskset", "-c", machine.text_of(cpus), rt, "-C", str(folder / project), *arguments]
        if not is_new:
            once(command, said)
        taken = []
        for _ in range(repeats or usual):
            if is_new:
                shutil.rmtree(folder / project / KEPT, ignore_errors=True)
            taken.append(once(command, said))
        found[metric] = statistics.median(taken)
    return found
