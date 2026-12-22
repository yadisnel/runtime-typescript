"""Prose check of every document of the repository, in English (D-038).

    python3 -I scripts/check-prose.py [<file.md> ...]

Without arguments it reads README.md, every CLAUDE.md, docs/, specs/ and the constitution, with the English signs of
prose_signs.py (Wikipedia's «Signs of AI writing» and the atbion prose rules), in two profiles:

- Narrative documents (README.md, every CLAUDE.md, docs/ and the constitution) get every sign. The fixed field lines of
  docs/decisions.md (`- Decision: …`, `- Affects: …`) are exempt from the inline-header sign.
- Specification artifacts (specs/) get every language sign. The structural signs (paragraph and sentence rhythm,
  heading case and levels, bold runs, inline headers, enumerations of three, section preambles, tails after a colon)
  read the mandatory Spec Kit format as prose: «Specification 001: Foundation» headings, `**FR-001**` ids, `[US1]`
  story tags, one-line «Independent test:» paragraphs and API entries of one sentence. They do not run there, as the
  atbion specification repositories already do with their narrative-only strict check (tradius-specs, check-prose.sh).
Prints each sign with its excerpt and `OK` when no file has one. Exit status 0 or 1.
"""

import pathlib
import re
import sys
from collections import defaultdict

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

from prose_signs import KIND_MARKDOWN, analyse  # noqa: E402

ROOTS = ("README.md", "CLAUDE.md", "docs", "specs", ".specify/memory", "crates", "std", "registry", "e2e", "bench",
         "editors", "examples")
SKIP_PARTS = {"vendor", "node_modules", "target"}
# Fixed formats of the specifications, matched against the excerpt of an inline-header hit.
FORMAT_LINE = re.compile(
    r"^(?:- )?(?:\*\*(?:FR|SC)-\d{3}\*\*|\[[ xX]\] T\d{3}|(?:Date and author|Decision|Context|Affects|Reason|Replaced by|Partly replaced by|Replaces)\b)"
)
MAX_EXCERPTS = 4
# A quotation is somebody else's words, or a phrase named as an example of a forbidden pattern; it is data of the
# text, not its prose. The atbion tics detector (tradius-specs/scripts/detect-prose-tics.py, strip_quotations) does the
# same with «…». A quotation is collapsed over the whole text, since a quoted sentence may wrap.
QUOTATION = re.compile(r"\"[^\"\n]{1,300}\"")
# The atbion common block of a CLAUDE.md is shared by every atbion project and changes whole in all of them at once,
# never in one file (its own rule); its text is checked where it is written, so it is left out here.
COMMON_BLOCK = re.compile(r"<!-- atbion-common-rules:start.*?<!-- atbion-common-rules:end -->", re.S)


def documents(root: pathlib.Path, args: list[str]) -> list[pathlib.Path]:
    if args:
        return [pathlib.Path(a) for a in args]
    found: list[pathlib.Path] = []
    for name in ROOTS:
        path = root / name
        if path.is_file():
            found.append(path)
        elif path.is_dir():
            found.extend(p for p in path.rglob("*.md") if not SKIP_PARTS & set(p.parts))
    return sorted(found)


# Signs that judge the form of a page, not its language; see the module docstring.
STRUCTURAL = {"ON1", "ON2", "ON5", "ON6", "ON12", "ON13", "WP3.5", "WP4.1", "WP4.2", "WP4.3", "WP4.4", "WP5.5", "WP8.4", "WP8.12"}


# HTML comments, such as the markers of generated sections, are not read by anyone as prose.
HTML_COMMENT = re.compile(r"<!--.*?-->", re.S)

# The fields before a page of the diagnostics catalogue (016), which are data.
FRONT_MATTER = re.compile(r"\A\+\+\+\n.*?^\+\+\+\n", re.S | re.M)


def exempt(path: pathlib.Path, sign: str, excerpt: str) -> bool:
    if "specs" in path.parts and sign in STRUCTURAL:
        return True
    return sign == "WP4.3" and bool(FORMAT_LINE.match(excerpt.strip()))


def main() -> int:
    root = pathlib.Path(__file__).resolve().parent.parent
    failing = 0
    files = documents(root, sys.argv[1:])
    for path in files:
        hits = [h for h in analyse(QUOTATION.sub('"…"', HTML_COMMENT.sub("", COMMON_BLOCK.sub("", FRONT_MATTER.sub("", path.read_text(encoding="utf-8"))))), "en", KIND_MARKDOWN) if not exempt(path, h.sign, h.excerpt)]
        if not hits:
            continue
        failing += 1
        grouped: dict[tuple[str, str], list[str]] = defaultdict(list)
        for hit in hits:
            grouped[(hit.sign, hit.name)].append(hit.excerpt)
        shown = path.relative_to(root) if path.is_absolute() and root in path.parents else path
        print(f"{shown}")
        for (sign, name), excerpts in sorted(grouped.items()):
            print(f"  {sign} {name}: {len(excerpts)}")
            for excerpt in excerpts[:MAX_EXCERPTS]:
                print(f"      …{excerpt}…")
    print(f"{len(files)} files, {failing} with prose signs")
    print("OK" if not failing else "prose signs found")
    return 0 if not failing else 1


if __name__ == "__main__":
    sys.exit(main())
