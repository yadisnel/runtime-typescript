import { expect, test } from "rt:test";

import { type Block, blocksOf, type Inline, inlinesOf } from "../src/lib/markdown.ts";

/** The blocks as one line each, which is easier to compare. */
function plain(inlines: readonly Inline[]): string {
  return inlines.map((one) => {
      switch (one.kind) {
        case "text":
          return one.text;
        case "code":
          return `<c ${one.text}>`;
        case "link":
          return `<${one.href} ${plain(one.inside)}>`;
        default:
          return `<${one.kind} ${plain(one.inside)}>`;
      }
    }).join("");
}

function shown(block: Block): string {
  switch (block.kind) {
    case "heading":
      return `h${block.level} ${plain(block.inside)}`;
    case "paragraph":
      return `p ${plain(block.inside)}`;
    case "code":
      return `code ${JSON.stringify(block.text)}`;
    case "list":
      return `${block.isOrdered ? "ol" : "ul"} ${block.items.map(({ depth, inside }) => `${depth}:${plain(inside)}`).join("|")}`;
    case "quote":
      return `quote (${block.blocks.map(shown).join("; ")})`;
    case "table":
      return `table ${[block.head, ...block.rows].map((row) => row.map(plain).join(",")).join("|")}`;
    case "rule":
      return "rule";
  }
}

function read(text: string): string[] {
  return blocksOf(text).map(shown);
}

test("a readme has headings, paragraphs, code, lists, quotes, tables and rules", () => {
  expect(read("# Dates\r\n\r\nReads the\ndays.\n## Use ##\n")).toEqual([
    "h1 Dates",
    "p Reads the days.",
    "h2 Use",
  ]);
  expect(read("```ts\nconst a = 1;\n\n# no\n```\nafter")).toEqual([
    "code \"const a = 1;\\n\\n# no\"",
    "p after",
  ]);
  expect(read("~~~\nnever closed")).toEqual(["code \"never closed\""]);
  expect(read("- one\n  more\n  - inside\n- two\n\n1. first\n2) second")).toEqual([
    "ul 0:one more|1:inside|0:two",
    "ol 0:first|0:second",
  ]);
  expect(read("> said\n> > twice\n\n---")).toEqual(["quote (p said; quote (p twice))", "rule"]);
  expect(read("| a | b |\n|---|:-:|\n| 1 | `x` |\n\nend")).toEqual(["table a,b|1,<c x>", "p end"]);
  expect(read("a | b\nno table")).toEqual(["p a | b no table"]);
});

test("a text has code, emphasis and links", () => {
  expect(plain(inlinesOf("a `b*c*` **d _e_** *f* 2*3*4 snake_case_name"))).toBe(
    "a <c b*c*> <strong d <em e>> <em f> 2*3*4 snake_case_name",
  );
  expect(
    plain(inlinesOf("[docs](https://a.test/x \"title\") <https://b.test> http://c.test.")),
  ).toBe("<https://a.test/x docs> <https://b.test https://b.test> <http://c.test http://c.test>.");
  expect(plain(inlinesOf("[![Build](https://a.test/b.svg)](https://a.test) ![Cat](cat.png)"))).toBe(
    "<https://a.test Build> Cat",
  );
});

test("a link that is not of the web is only its text", () => {
  for (const href of ["javascript:alert", "data:text/html,x", "//a.test", "./file.md", "#part"]) {
    expect(plain(inlinesOf(`[here](${href})`))).toBe("here");
  }
  expect(plain(inlinesOf("<script>alert(1)</script>"))).toBe("<script>alert(1)</script>");
});

test("a long text that never ends what it begins does not take long", () => {
  const start = Date.now();
  for (const piece of ["[", "](", "**a ", "`", "> ", "<http://", "|-", "[![", "- "]) {
    blocksOf(piece.repeat(100_000));
  }
  expect(Date.now() - start < 5_000).toBe(true);
});
