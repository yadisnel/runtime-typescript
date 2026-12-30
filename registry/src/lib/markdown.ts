// The part of Markdown that a readme and a comment of the code use, as a tree that the pages write. Somebody else wrote the
// text: its HTML is text, and a link leads only to the web.

import { i32 } from "rt:num";

export type Inline = { readonly kind: "text"; readonly text: string } | {
    readonly kind: "code";
    readonly text: string;
  } | { readonly kind: "strong"; readonly inside: readonly Inline[] } | {
    readonly kind: "em";
    readonly inside: readonly Inline[];
  } | { readonly kind: "link"; readonly href: string; readonly inside: readonly Inline[] };

interface Item {
  /** How many lists it is inside of. */
  readonly depth: i32;
  readonly inside: readonly Inline[];
}

export type Block = {
  readonly kind: "heading";
  readonly level: i32;
  readonly inside: readonly Inline[];
} | { readonly kind: "paragraph"; readonly inside: readonly Inline[] } | {
    readonly kind: "code";
    readonly text: string;
  } | { readonly kind: "list"; readonly isOrdered: boolean; readonly items: readonly Item[] } | {
    readonly kind: "quote";
    readonly blocks: readonly Block[];
  } | {
    readonly kind: "table";
    readonly head: readonly (readonly Inline[])[];
    readonly rows: readonly (readonly (readonly Inline[])[])[];
  } | { readonly kind: "rule" };

/** Each part refuses the sign that starts it, so that a text of only that sign is read once. */
const INLINE = new RegExp(
  [
    "`([^`]+)`",
    String.raw`\[!\[([^[\]]*)\]\([^()\s]*\)\]\(([^()\s]+)\)`,
    String.raw`(!?)\[([^[\]]*)\]\(([^()\s]+)(?:\s+"[^"()]*")?\)`,
    String.raw`\*\*([^*]+)\*\*`,
    String.raw`(?<![\w*])\*([^*\s][^*]*)\*(?![\w*])`,
    String.raw`(?<!\w)_([^_\s][^_]*)_(?!\w)`,
    String.raw`<?(https?:\/\/[^\s<>()"'\u0060]*[^\s<>()"'\u0060.,:;!?])>?`,
  ].join("|"),
  "g",
);
const WEB = /^https?:\/\//i;
const FENCE = /^ {0,3}(`{3,}|~{3,})/;
const HEADING = /^ {0,3}(#{1,6})\s+(.*)$/;
const CLOSING = /\s#+$/;
const RULE = /^(?:-{3,}|\*{3,}|_{3,})$/;
const ITEM = /^(\s{0,12})(?:[-*+]|(\d{1,9})[.)])\s+(.*)$/;
const QUOTE = /^ {0,3}> ?/;
const DIVISION = /^\s*\|?\s*:?-+:?\s*(?:\|\s*:?-+:?\s*)*\|?\s*$/;
/** How deep a quote or an emphasis is read. What is deeper is text. */
const MOST_DEPTH = 4;
const INDENT = 2;

function linkOf(href: string, inside: readonly Inline[]): readonly Inline[] {
  return WEB.test(href) ? [{ kind: "link", href, inside }] : inside;
}

/** What a match of `INLINE` is. */
function partOf(match: RegExpExecArray, depth: i32): readonly Inline[] {
  const [, code, badge, badgeHref, image, label, href, strong, star, line, address] = match;
  if (code !== undefined) {
    return [{ kind: "code", text: code }];
  }
  if (badge !== undefined && badgeHref !== undefined) {
    return linkOf(badgeHref, [{ kind: "text", text: badge }]);
  }
  if (label !== undefined && href !== undefined) {
    // The page asks no other server for a picture: its text is there.
    return image === "!"
      ? [{ kind: "text", text: label }]
      : linkOf(href, inlinesOf(label, depth + 1));
  }
  if (strong !== undefined) {
    return [{ kind: "strong", inside: inlinesOf(strong, depth + 1) }];
  }
  const leaning = star ?? line;
  if (leaning !== undefined) {
    return [{ kind: "em", inside: inlinesOf(leaning, depth + 1) }];
  }
  return address === undefined ? [] : linkOf(address, [{ kind: "text", text: address }]);
}

/** The parts of a text. */
export function inlinesOf(text: string, depth: i32 = 0): readonly Inline[] {
  if (depth > MOST_DEPTH) {
    return [{ kind: "text", text }];
  }
  const parts: Inline[] = [];
  let at = 0;
  for (const match of text.matchAll(INLINE)) {
    const { index } = match;
    if (index > at) {
      parts.push({ kind: "text", text: text.slice(at, index) });
    }
    for (const part of partOf(match, depth)) {
      parts.push(part);
    }
    at = index + match[0].length;
  }
  if (at < text.length) {
    parts.push({ kind: "text", text: text.slice(at) });
  }
  return parts;
}

function isRule(line: string): boolean {
  return RULE.test(line.replaceAll(" ", ""));
}

/** The cells of a row. */
function cellsOf(line: string): readonly (readonly Inline[])[] {
  const row = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  return row.split("|").map((cell) => inlinesOf(cell.trim()));
}

class Reader {
  readonly #lines: readonly string[];
  readonly #depth: i32;
  #at = 0;

  constructor(lines: readonly string[], depth: i32) {
    this.#lines = lines;
    this.#depth = depth;
  }

  #line(ahead: number = 0): string {
    return this.#lines[this.#at + ahead] ?? "";
  }

  #isOver(): boolean {
    return this.#at >= this.#lines.length;
  }

  read(): Block[] {
    const blocks: Block[] = [];
    while (!this.#isOver()) {
      if (this.#line().trim() === "") {
        this.#at += 1;
      } else {
        blocks.push(this.#block());
      }
    }
    return blocks;
  }

  #block(): Block {
    const line = this.#line();
    const fence = FENCE.exec(line);
    if (fence !== null) {
      return this.#code(fence[1] ?? "");
    }
    const heading = HEADING.exec(line);
    if (heading !== null) {
      this.#at += 1;
      const [, signs = "", text = ""] = heading;
      const inside = inlinesOf(text.trim().replace(CLOSING, ""));
      return { kind: "heading", level: i32(signs.length), inside };
    }
    if (isRule(line)) {
      this.#at += 1;
      return { kind: "rule" };
    }
    if (this.#isQuote()) {
      return this.#quote();
    }
    if (ITEM.test(line)) {
      return this.#list();
    }
    return this.#isTable() ? this.#table() : this.#paragraph();
  }

  #isQuote(): boolean {
    return this.#depth < MOST_DEPTH && QUOTE.test(this.#line());
  }

  #isTable(): boolean {
    const next = this.#line(1);
    return this.#line().includes("|") && next.includes("|") && DIVISION.test(next);
  }

  #code(fence: string): Block {
    const lines: string[] = [];
    this.#at += 1;
    while (!this.#isOver() && !this.#line().trimStart().startsWith(fence)) {
      lines.push(this.#line());
      this.#at += 1;
    }
    this.#at += 1;
    return { kind: "code", text: lines.join("\n") };
  }

  #quote(): Block {
    const lines: string[] = [];
    while (!this.#isOver() && QUOTE.test(this.#line())) {
      lines.push(this.#line().replace(QUOTE, ""));
      this.#at += 1;
    }
    return { kind: "quote", blocks: new Reader(lines, this.#depth + 1).read() };
  }

  #list(): Block {
    const items: { depth: i32; lines: string[] }[] = [];
    const isOrdered = ITEM.exec(this.#line())?.[2] !== undefined;
    const margins: number[] = [];
    while (!this.#isOver() && this.#line().trim() !== "") {
      const [, margin = "", number, text = ""] = ITEM.exec(this.#line()) ?? [];
      const last = items.at(-1);
      if (text === "" && last !== undefined) {
        last.lines.push(this.#line().trim());
      } else if (margin.length < INDENT && (number !== undefined) !== isOrdered) {
        break;
      } else {
        while (margins.length > 0 && (margins.at(-1) ?? 0) >= margin.length) {
          margins.pop();
        }
        items.push({ depth: i32(margins.length), lines: [text] });
        margins.push(margin.length);
      }
      this.#at += 1;
    }
    return {
      kind: "list",
      isOrdered,
      items: items.map(({ depth, lines }) => ({ depth, inside: inlinesOf(lines.join(" ")) })),
    };
  }

  #table(): Block {
    const head = cellsOf(this.#line());
    this.#at += 2;
    const rows: (readonly (readonly Inline[])[])[] = [];
    while (!this.#isOver() && this.#line().includes("|")) {
      rows.push(cellsOf(this.#line()));
      this.#at += 1;
    }
    return { kind: "table", head, rows };
  }

  /** Whether the line starts something that is no paragraph. */
  #isOther(): boolean {
    const line = this.#line();
    return line.trim() === "" ||
      FENCE.test(line) ||
      HEADING.test(line) ||
      isRule(line) ||
      ITEM.test(line) ||
      this.#isQuote() ||
      this.#isTable();
  }

  #paragraph(): Block {
    const lines = [this.#line().trim()];
    this.#at += 1;
    while (!this.#isOver() && !this.#isOther()) {
      lines.push(this.#line().trim());
      this.#at += 1;
    }
    return { kind: "paragraph", inside: inlinesOf(lines.join(" ")) };
  }
}

/** Whether an address that somebody wrote is one of the web. */
export function isWeb(address: string): boolean {
  return WEB.test(address);
}

/** The blocks of a text. */
export function blocksOf(text: string): Block[] {
  return new Reader(text.replaceAll("\r\n", "\n").split("\n"), 0).read();
}
