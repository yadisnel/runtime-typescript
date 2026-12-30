// The text of a message from its HTML (050 FR-004), for who reads mail without HTML.

import { unescapeHtml } from "../text/html.ts";
import { declarationsOf } from "./css.ts";
import { CloseTag, OpenTag, TextToken, tokensOf } from "./tokens.ts";

/** The elements that nobody reads. */
const UNSEEN = new Set(["head", "script", "style", "template", "title"]);
/** The elements with an empty line before and after them. */
const APART = new Set([
  "blockquote",
  "dl",
  "h1",
  "h2",
  "h3",
  "h4",
  "h5",
  "h6",
  "hr",
  "ol",
  "p",
  "pre",
  "ul",
]);
/** The elements that start and end a line. */
const OF_LINE = new Set([
  "address",
  "article",
  "aside",
  "dd",
  "div",
  "dt",
  "figcaption",
  "figure",
  "footer",
  "header",
  "li",
  "main",
  "nav",
  "section",
  "table",
  "tr",
]);
const LINK = "a";
const LIST_ITEM = "li";
const PREFORMATTED = "pre";
const RULE = "----------";
/** The schemes that a person does not read in an address. */
const SCHEME = /^(?:mailto|tel):/i;
const SPACES = /[ \t\n\r\f\u00a0]+/g;
const FIRST_LINE_END = /^\r?\n/;
const LINE_SPACES = /[ \t]+\n/g;

interface List {
  readonly isOrdered: boolean;
  count: number;
}

/** A link that is open, with where its text starts. */
interface OpenLink {
  readonly href: string;
  readonly start: number;
}

/** An element that is not shown, with how many of its name are open inside it. */
interface Hidden {
  readonly name: string;
  depth: number;
}

function isHidden({ name, attributes }: OpenTag): boolean {
  if (UNSEEN.has(name) || attributes.has("hidden")) {
    return true;
  }
  const style = attributes.get("style");
  return (
    style !== undefined &&
    declarationsOf(style).some((one) =>
      one.name === "display" && one.value.toLowerCase() === "none")
  );
}

/** What a list has around it: nothing, or a line. */
function breaksOf(name: string, isInList: boolean): number {
  if (APART.has(name)) {
    return isInList && (name === "ul" || name === "ol") ? 1 : 2;
  }
  return OF_LINE.has(name) ? 1 : 0;
}

/** The text that has been read. */
class Reader {
  #text = "";
  /** The ends of line, a space and the mark of an item that go before the next text. */
  #breaks = 0;
  #hasSpace = false;
  #mark = "";
  #preformatted = 0;
  /** Whether nothing goes yet inside the last `pre`: HTML leaves out an end of line there. */
  #isPreStart = false;
  #hidden: Hidden | null = null;
  #link: OpenLink | null = null;
  readonly #lists: List[] = [];

  /** The text, without the spaces at its ends. */
  whole(): string {
    return this.#text.replace(LINE_SPACES, "\n").trim();
  }

  #break(count: number): void {
    if (count > 0) {
      this.#breaks = Math.max(this.#breaks, count);
      this.#hasSpace = false;
    }
  }

  /** Writes `text` after what waits to go before it. */
  #write(text: string): void {
    if (this.#text !== "") {
      this.#text += this.#breaks > 0 ? "\n".repeat(this.#breaks) : this.#hasSpace ? " " : "";
    }
    this.#text += this.#mark + text;
    this.#breaks = 0;
    this.#hasSpace = false;
    this.#mark = "";
  }

  text(source: string): void {
    if (this.#hidden !== null) {
      return;
    }
    const isPreStart = this.#isPreStart;
    this.#isPreStart = false;
    this.#say(unescapeHtml(isPreStart ? source.replace(FIRST_LINE_END, "") : source));
  }

  /** Adds a text without references, as that of an attribute. */
  #say(text: string): void {
    if (this.#preformatted > 0) {
      this.#write(text);
      return;
    }
    const flat = text.replace(SPACES, " ");
    const shown = flat.trim();
    if (flat.startsWith(" ") && this.#breaks === 0) {
      this.#hasSpace = true;
    }
    if (shown !== "") {
      this.#write(shown);
      this.#hasSpace = flat.endsWith(" ");
    }
  }

  open(tag: OpenTag): void {
    const { name } = tag;
    if (this.#hidden !== null) {
      this.#hidden.depth += name === this.#hidden.name && !tag.isEmpty ? 1 : 0;
      return;
    }
    if (isHidden(tag)) {
      this.#hidden = tag.isEmpty ? null : { name, depth: 1 };
      return;
    }
    this.#break(breaksOf(name, this.#lists.length > 0));
    this.#start(tag);
  }

  /** What an element that is shown starts. */
  #start({ name, attributes }: OpenTag): void {
    this.#isPreStart = false;
    switch (name) {
      case "br":
        this.#breaks += 1;
        break;
      case "hr":
        this.#write(RULE);
        this.#break(2);
        break;
      case "img":
        this.#say(attributes.get("alt") ?? "");
        break;
      case "td":
      case "th":
        this.#hasSpace = this.#breaks === 0;
        break;
      case PREFORMATTED:
        this.#preformatted += 1;
        this.#isPreStart = true;
        break;
      case "ul":
      case "ol":
        this.#lists.push({ isOrdered: name === "ol", count: 0 });
        break;
      case LIST_ITEM:
        this.#mark = this.#markOfItem();
        break;
      case LINK:
        this.#link = { href: attributes.get("href") ?? "", start: this.#text.length };
        break;
      default:
        break;
    }
  }

  #markOfItem(): string {
    const list = this.#lists.at(-1);
    if (list === undefined) {
      return "- ";
    }
    list.count += 1;
    const indent = "  ".repeat(this.#lists.length - 1);
    return `${indent}${list.isOrdered ? `${list.count}.` : "-"} `;
  }

  close(name: string): void {
    if (this.#hidden !== null) {
      if (name === this.#hidden.name) {
        this.#hidden.depth -= 1;
        this.#hidden = this.#hidden.depth === 0 ? null : this.#hidden;
      }
      return;
    }
    if (name === LINK) {
      this.#endLink();
    } else if (name === PREFORMATTED) {
      this.#preformatted = Math.max(0, this.#preformatted - 1);
    } else if (name === "ul" || name === "ol") {
      this.#lists.pop();
    } else if (name === LIST_ITEM) {
      this.#mark = "";
    }
    this.#break(breaksOf(name, this.#lists.length > 0));
  }

  /** Writes where the link goes, unless its text already says it. */
  #endLink(): void {
    const link = this.#link;
    this.#link = null;
    if (link === null || link.href === "" || link.href.startsWith("#")) {
      return;
    }
    const shown = this.#text.slice(link.start).trim();
    const address = link.href.replace(SCHEME, "").replace(SPACES, " ").trim();
    if (shown === address) {
      return;
    }
    this.#breaks = 0;
    this.#hasSpace = shown !== "";
    this.#write(shown === "" ? address : `(${address})`);
  }
}

/** The text that somebody reads in `html`, with the addresses of its links. */
export function textOf(html: string): string {
  const reader = new Reader();
  for (const token of tokensOf(html)) {
    if (token instanceof OpenTag) {
      reader.open(token);
    } else if (token instanceof CloseTag) {
      reader.close(token.name);
    } else if (token instanceof TextToken) {
      reader.text(token.source);
    }
  }
  return reader.whole();
}
