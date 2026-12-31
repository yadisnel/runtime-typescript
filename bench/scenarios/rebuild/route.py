"""Writes a route of over 300 lines, as the long ones of an application, in a copy of examples/modules-200.

Usage: route.py <project>

The route is `src/routes/long.tsx`: ten lists of records, each with its type, its totals, its filter and its table. Its
title comes from a call of `comptime`, which a build that changes another module has in the cache.
"""

import pathlib
import sys

ROUTE = "src/routes/long.tsx"
SECTIONS = 10

SECTION = """
interface Record{n} {{
  readonly id: number;
  name: string;
  tags: string[];
  weight?: number;
}}

const records{n}: Record{n}[] = [
  {{ id: {n}1, name: "first", tags: ["a", "b"] }},
  {{ id: {n}2, name: "second", tags: [], weight: 2.5 }},
];

function score{n}(item: Record{n}): number {{
  let total = item.id * 31 + item.name.length;
  for (const tag of item.tags) {{
    total += tag.charCodeAt(0) % 7;
  }}
  return item.weight === undefined ? total : total * item.weight;
}}

function Table{n}({{ search }}: {{ search: string }}) {{
  const found = records{n}.filter((item) => item.name.includes(search));
  if (found.length === 0) return <p>Nothing in list {n}</p>;
  return (
    <section class={{found.length > 1 ? "many" : "one"}}>
      <h2>List {n}</h2>
      <ul>
        {{found.map((item) => <li>{{`${{item.name}}: ${{score{n}(item)}}`}}</li>)}}
      </ul>
    </section>
  );
}}
"""


TITLE = 'const title = comptime(() => ["long", "route"].join(" "));\n'


def route() -> str:
    numbers = range(1, SECTIONS + 1)
    tables = "".join(f'      <Table{number} search="s" />\n' for number in numbers)
    page = f"\nexport default function Page() {{\n  return (\n    <main>\n      <h1>{{title}}</h1>\n{tables}    </main>\n  );\n}}\n"
    return TITLE + "".join(SECTION.format(n=number) for number in numbers) + page


if __name__ == "__main__":
    (pathlib.Path(sys.argv[1]) / ROUTE).write_text(route(), encoding="utf-8")
