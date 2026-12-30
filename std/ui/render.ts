// The page that an element is: whole, or in the chunks in which it is sent (042 FR-004, FR-005).
// @internal

import { detached } from "../core/native.ts";
import type { Ctx } from "../web/context.ts";
import { type Block, type Element, Output, Page } from "./html.ts";
import type { Segments } from "./segments.ts";

const DOCTYPE = "<!DOCTYPE html>";
const TYPE = "content-type";
const HTML_TYPE = "text/html; charset=utf-8";
const OK: i32 = 200;
/** Puts the content of a block in its place, and its elements of the head before the others: the first title wins. */
const SWAP =
  "$rs=(i,g=x=>document.getElementById(x+i))=>{let a=g(\"s\"),t=g(\"t\"),h=g(\"h\"),n;" +
  "while((n=a.nextSibling).data!=\"/s\"+i)n.remove();n.remove();a.replaceWith(t.content);t.remove();" +
  "h&&(document.head.prepend(h.content),h.remove())};";

/** Puts at the end of the head what is in the `template` before the script. */
const ADD =
  "{let s=document.currentScript,t=s.previousSibling;document.head.append(t.content);t.remove();s.remove()}";

/** A part of the head that may come after the page has begun. It never fails. */
export interface Late {
  readonly whole: Promise<string>;
}

/** A page whose first part is known. */
interface Opened {
  readonly shell: string;
  /** The chunks after it; none when the page is whole. */
  readonly rest: AsyncGenerator<string, void, void> | null;
  /** The mark of the layout whose content this is; empty for a whole page. */
  readonly segment: string;
}

/** The style sheets of a page of a route (045 FR-005). The compiler writes it. */
export interface Styles {
  /** What the client is told of each sheet before the page: the values of its `Link` (068 FR-008). */
  readonly hints: readonly string[];
  /** The rules that the page may need for what it draws first, of each sheet. */
  readonly css: readonly string[];
  /** The links of the sheets that the page waits for. */
  readonly head: string;
  /** Those of the sheets that come after it. */
  readonly end: string;
}

export const NO_STYLES: Styles = { hints: [], css: [], head: "", end: "" };

interface Around {
  /** What the head has after the elements that the components give. */
  readonly head: string | Late;
  readonly styles: Styles;
  /** That of the request, for a page of a route. */
  readonly ctx: Ctx | null;
  /** What the browser has of the page, when the client router asks for the rest. */
  readonly segments: Segments | null;
}

/** The status and the headers of an answer with a page. */
export interface RenderOptions {
  status?: i32;
  headers?: HeadersInit;
  /** Whether what waits goes after the rest of the page. By default it does. */
  stream?: boolean;
}

function started(element: Element, page: Page): Output {
  const output = new Output(page, { block: null, choice: null, boundary: null });
  output.element(element);
  return output;
}

/** The document `html` with `end` after everything that it shows. */
function withEnd(html: string, end: string): string {
  const place = html.lastIndexOf("</body>");
  return end === "" || place < 0 ? html + end : html.slice(0, place) + end + html.slice(place);
}

/** What `styles` put in the head of the page of `ctx`. */
function headOfStyles({ css, head }: Styles, ctx: Ctx | null): string {
  if (css.length === 0) {
    return head;
  }
  const nonce = ctx?.cspNonce ?? "";
  const open = nonce === "" ? "<style>" : `<style nonce="${nonce}">`;
  return head + css.map((rules) => `${open}${rules}</style>`).join("");
}

function shellOf(output: Output, last: string, end: string): string {
  const html = withEnd(output.text(), end);
  const head = output.page.takeHead() + last;
  const start = html.startsWith("<html") ? DOCTYPE : "";
  const place = html.indexOf("</head>");
  // Without a `<head>`, a browser puts there the elements of one that are at the start.
  return place < 0
    ? start + (start === "" ? head + html : withHead(html, head))
    : start + html.slice(0, place) + head + html.slice(place);
}

/** The document `html`, which has no `<head>`, with one. */
function withHead(html: string, head: string): string {
  const end = html.indexOf(">") + 1;
  return head === "" ? html : `${html.slice(0, end)}<head>${head}</head>${html.slice(end)}`;
}

/**
 * The HTML of an element, after every part of it.
 * @example
 * ```ts
 * console.log(await renderToString(<p>{"a < b"}</p>)); // <p>a &lt; b</p>
 * ```
 */
export async function renderToString(element: Element): Promise<string> {
  const output = started(element, new Page(true, null));
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  return shellOf(output, "", "");
}

/** A block whose content is known. */
interface Ready {
  readonly block: Block;
  readonly content: Output;
}

/** The tag that starts a script of the page. */
function scriptOf(nonce: string): string {
  return nonce === "" ? "<script>" : `<script nonce="${nonce}">`;
}

/** How the chunks after the first one go. */
interface Following {
  /** The part of the head that comes later. */
  readonly late: Promise<string> | null;
  /** The tag that starts a script; none for the client router, which puts each chunk in its place itself. */
  readonly open: string | null;
  /** What goes, by the blocks around it; none for the whole page. */
  readonly parts: readonly Block[] | null;
}

/** The block that has the place of `block`, if it is not in the first chunk. */
function around(block: Block): Block | null {
  let outer = block.parent;
  while (outer !== null && outer.isPart) {
    outer = outer.parent;
  }
  return outer;
}

/** Whether `block` is inside one of `parts`. */
function isInside(block: Block, parts: readonly Block[] | null): boolean {
  let outer = parts === null ? null : block.parent;
  while (outer !== null && parts?.includes(outer) === false) {
    outer = outer.parent;
  }
  return parts === null || outer !== null;
}

/** Waits for what nobody reads. */
async function left(content: Promise<Output>): Promise<void> {
  await Promise.allSettled([content]);
}

/** The chunks after the first one. */
async function* restOf(page: Page, { late, open, parts }: Following): AsyncGenerator<
  string,
  void,
  void
> {
  const waiting = new Map<Block | null, Promise<Ready | string>>();
  if (late !== null) {
    waiting.set(null, late);
  }
  const sent = new Set<Block>();
  const held: Ready[] = [];
  const isPlaced = ({ block }: Ready): boolean => {
    const outer = around(block);
    return outer === null || sent.has(outer);
  };
  let script = SWAP;
  while (page.blocks.length > 0 || waiting.size > 0) {
    for (const block of page.blocks.splice(0)) {
      if (block.content !== null && isInside(block, parts)) {
        waiting.set(block, block.content.then((content) => ({ block, content })));
      } else if (block.content !== null) {
        detached(left(block.content));
      }
    }
    if (waiting.size === 0) {
      return;
    }
    const ready = await Promise.race(waiting.values());
    if (typeof ready === "string") {
      waiting.delete(null);
      yield ready === "" ? "" : lateOf(ready, open);
      continue;
    }
    waiting.delete(ready.block);
    held.push(ready);
    // The place of a block is in the content of the one around it.
    let next = held.findIndex(isPlaced);
    while (next >= 0) {
      for (const { block, content } of held.splice(next, 1)) {
        sent.add(block);
        yield chunkOf(block, content, open === null ? null : open + script);
        script = "";
      }
      next = held.findIndex(isPlaced);
    }
  }
}

/** The part of the head `html`, which goes after the others. */
function lateOf(html: string, open: string | null): string {
  return open === null ? headPart(html) : `<template>${html}</template>${open}${ADD}</script>`;
}

/** A part of the head for the client router. */
function headPart(html: string): string {
  return `<template data-rt-head>${html}</template>`;
}

function chunkOf(block: Block, content: Output, start: string | null): string {
  const { id } = block;
  const head = content.page.takeHead();
  const added = head === "" ? "" : `<template id="h${id}">${head}</template>`;
  const swap = start === null ? "" : `${start}$rs(${id})</script>`;
  return `<template id="t${id}">${content.text()}</template>${added}${swap}`;
}

/** The text of `late`, if nothing outside the program has to come before it. */
async function soon(late: Late): Promise<string | null> {
  const turn = new Promise<null>((resolve) => {
    setTimeout(() => resolve(null), 0);
  });
  return await Promise.race([late.whole, turn]);
}

/** Renders the page up to where it waits, which is what its answer begins with. */
export async function opened(element: Element, { head, styles, ctx, segments }: Around): Promise<
  Opened
> {
  const page = new Page(false, ctx);
  const output = started(element, page);
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  const known = typeof head === "string" ? head : await soon(head);
  const last = (known ?? "") + headOfStyles(styles, ctx);
  const late = typeof head !== "string" && known === null ? head.whole : null;
  const taken = segments?.keeps(0) === true ? await segments.taken() : null;
  const isWhole = late === null && page.blocks.length === 0;
  page.hasBegun = true;
  if (taken !== null) {
    return {
      shell: headPart(page.takeHead() + last + styles.end) + taken.html,
      rest: isWhole ? null : restOf(page, { late, open: null, parts: taken.blocks }),
      segment: taken.mark,
    };
  }
  const shell = shellOf(output, last, styles.end);
  const following: Following = { late, open: scriptOf(ctx?.cspNonce ?? ""), parts: null };
  return { shell, rest: isWhole ? null : restOf(page, following), segment: "" };
}

/** The chunks of a page: what is around the blocks that wait, and each one when it is ready, in any order. */
export async function* chunksOf(element: Element): AsyncGenerator<string, void, void> {
  const { shell, rest } = await opened(element, {
    head: "",
    styles: NO_STYLES,
    ctx: null,
    segments: null,
  });
  yield shell;
  if (rest !== null) {
    yield* rest;
  }
}

async function* encoded(element: Element, isStream: boolean): AsyncGenerator<
  Uint8Array,
  void,
  void
> {
  const encoder = new TextEncoder();
  if (!isStream) {
    yield encoder.encode(await renderToString(element));
    return;
  }
  for await (const chunk of chunksOf(element)) {
    yield encoder.encode(chunk);
  }
}

/**
 * The answer with a page that is not of a route.
 * @example
 * ```ts
 * export function GET(): Response {
 *   return render(<p>Hello</p>, { status: 200 });
 * }
 * ```
 */
export function render(element: Element, options: RenderOptions = {}): Response {
  const { status = OK, stream = true } = options;
  const headers = new Headers(options.headers);
  if (!headers.has(TYPE)) {
    headers.set(TYPE, HTML_TYPE);
  }
  return new Response(ReadableStream.from(encoded(element, stream)), { status, headers });
}
