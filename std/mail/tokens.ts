// The parts of the HTML of a message: its tags with their attributes, and the texts between them.

import { unescapeHtml } from "../text/html.ts";

/** What a part of the HTML is. The references of a text and of a value are as they are written. */
export type Token = OpenTag | CloseTag | TextToken | OtherToken;

interface Attributes {
  readonly values: ReadonlyMap<string, string>;
  readonly unstyled: string;
}

export class OpenTag {
  readonly source: string;
  readonly name: string;
  /** The attributes by their name in small letters, without references. */
  readonly attributes: ReadonlyMap<string, string>;
  /** The tag without its `style`. */
  readonly unstyled: string;

  constructor(source: string, name: string, attributes: Attributes) {
    this.source = source;
    this.name = name;
    this.attributes = attributes.values;
    this.unstyled = attributes.unstyled;
  }

  /** Whether nothing goes inside it, so no tag ends it. */
  get isEmpty(): boolean {
    return EMPTY.has(this.name) || this.source.endsWith("/>");
  }
}

export class CloseTag {
  readonly source: string;
  readonly name: string;

  constructor(source: string, name: string) {
    this.source = source;
    this.name = name;
  }
}

export class TextToken {
  readonly source: string;

  constructor(source: string) {
    this.source = source;
  }
}

/** A comment or a declaration. The comments of Outlook have HTML inside. */
class OtherToken {
  readonly source: string;

  constructor(source: string) {
    this.source = source;
  }
}

/** The elements without an end tag (HTML, section 13.1.2). */
const EMPTY = new Set([
  "area",
  "base",
  "br",
  "col",
  "embed",
  "hr",
  "img",
  "input",
  "link",
  "meta",
  "source",
  "track",
  "wbr",
]);
/** The elements whose content is a text up to their end tag. */
const OF_TEXT = new Set(["script", "style", "textarea", "title"]);

const COMMENT = "<!--";
const COMMENT_END = "-->";
const LETTER = /^[a-z]/i;
const NAME = /^[^\s/>]+/;
const ATTRIBUTE = /([^\s"'>/=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+)))?/g;

/** The place after the `>` that ends the tag at `start`, or the end of the HTML. One inside a value ends nothing. */
function endOfTag(html: string, start: number): number {
  let quote = "";
  for (let at = start; at < html.length; at += 1) {
    const char = html.charAt(at);
    if (quote !== "") {
      quote = char === quote ? "" : quote;
    } else if (char === '"' || char === "'") {
      quote = char;
    } else if (char === ">") {
      return at + 1;
    }
  }
  return html.length;
}

/** The place after what is at `start` and ends with `mark`. */
function after(html: string, mark: string, start: number): number {
  const place = html.indexOf(mark, start);
  return place < 0 ? html.length : place + mark.length;
}

function openTag(source: string, name: string): OpenTag {
  const values = new Map<string, string>();
  const start = name.length + 1;
  let unstyled = "";
  let from = 0;
  for (const found of source.slice(start, -1).matchAll(ATTRIBUTE)) {
    const key = (found[1] ?? "").toLowerCase();
    // The first of two attributes with one name is the one that counts.
    if (!values.has(key)) {
      values.set(key, unescapeHtml(found[2] ?? found[3] ?? found[4] ?? ""));
    }
    if (key === "style") {
      const at = start + found.index;
      unstyled += source.slice(from, at).trimEnd();
      from = at + found[0].length;
    }
  }
  unstyled += source.slice(from);
  return new OpenTag(source, name.toLowerCase(), { values, unstyled });
}

/** The tag, the comment or the declaration that starts at `start`, or none when the `<` is a text. */
function tokenAt(html: string, start: number): Token | null {
  if (html.startsWith(COMMENT, start)) {
    return new OtherToken(html.slice(start, after(html, COMMENT_END, start + COMMENT.length)));
  }
  const next = html.charAt(start + 1);
  if (next === "!" || next === "?") {
    return new OtherToken(html.slice(start, after(html, ">", start)));
  }
  const isEnd = next === "/";
  const place = isEnd ? start + 2 : start + 1;
  if (!LETTER.test(html.charAt(place))) {
    return null;
  }
  const source = html.slice(start, endOfTag(html, place));
  const name = NAME.exec(source.slice(place - start))?.[0] ?? "";
  return isEnd ? new CloseTag(source, name.toLowerCase()) : openTag(source, name);
}

/** Where the text of an element with only text ends: at its end tag. */
function endOfText(html: string, name: string, start: number): number {
  const mark = `</${name}`;
  let at = html.indexOf("</", start);
  // The whole text in small letters can have another length, and its places would not be those of the HTML.
  while (at >= 0 && html.slice(at, at + mark.length).toLowerCase() !== mark) {
    at = html.indexOf("</", at + 1);
  }
  return at < 0 ? html.length : at;
}

/** The parts of `html`, in order. Together they are all of it. */
export function tokensOf(html: string): Token[] {
  const tokens: Token[] = [];
  let at = 0;
  let from = 0;
  const text = (end: number): void => {
    if (end > from) {
      tokens.push(new TextToken(html.slice(from, end)));
    }
  };
  while (at < html.length) {
    const start = html.indexOf("<", at);
    if (start < 0) {
      break;
    }
    const token = tokenAt(html, start);
    if (token === null) {
      at = start + 1;
      continue;
    }
    text(start);
    tokens.push(token);
    from = start + token.source.length;
    at = token instanceof OpenTag && OF_TEXT.has(token.name)
      ? endOfText(html, token.name, from)
      : from;
  }
  text(html.length);
  return tokens;
}
