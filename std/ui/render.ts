// The page that an element is: whole, or in the chunks in which it is sent.
// @internal

import { forgetFlash } from "../http/fn/flash_cookie.ts";
import type { Ctx } from "../web/context.ts";
import { type Block, type Element, Output, Page } from "./html.ts";
import type { Segments } from "./segments.ts";

const DOCTYPE = "<!DOCTYPE html>";
const TYPE = "content-type";
const HTML_TYPE = "text/html; charset=utf-8";
const OK: i32 = 200;
/** Puts the content of a block in its place, and its elements of the head before the others: the first title wins. */
const SWAP =
  '$rs=(i,g=x=>document.getElementById(x+i))=>{let a=g("s"),t=g("t"),h=g("h"),n;' +
  'while((n=a.nextSibling).data!="/s"+i)n.remove();n.remove();a.replaceWith(t.content);t.remove();' +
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

/** The style sheets of a page of a route. The compiler writes it. */
export interface Styles {
  /** What the client is told of each sheet before the page: the values of its `Link`. */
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
  /** The request that the page answers. Its scripts and its styles have its nonce, and its forms the token of its browser. */
  ctx?: Ctx;
  /** Whether what waits goes after the rest of the page. By default it does in a page with `ctx`; no other one can. */
  stream?: boolean;
}

function started(element: Element, page: Page): Output {
  const output = new Output(page, { choice: null, boundary: null });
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

function shellOf(output: Output, last: string, end: string, isShared: boolean): string {
  const html = withEnd(output.text(), end);
  const given = output.page.takeHead() + last;
  const head = isShared ? ofPage(given) : given;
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
  return await shellIn(element, new Page(true, null));
}

/** What `page` begins with when `element` is what it shows: all of it, for a whole page. */
async function shellIn(element: Element, page: Page): Promise<string> {
  const output = started(element, page);
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  return shellOf(output, "", "", false);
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
  /** Whether the client router has to know what the page gave the head. */
  readonly isShared: boolean;
}

/** The chunks after the first one. */
async function* restOf(page: Page, { late, open, isShared }: Following): AsyncGenerator<
  string,
  void,
  void
> {
  const waiting = new Map<Block | null, Promise<Ready | string>>();
  if (late !== null) {
    waiting.set(null, late);
  }
  let script = SWAP;
  while (page.blocks.length > 0 || waiting.size > 0) {
    for (const block of page.blocks.splice(0)) {
      if (block.content !== null) {
        waiting.set(block, block.content.then((content) => ({ block, content })));
      }
    }
    if (waiting.size === 0) {
      return;
    }
    const ready = await Promise.race(waiting.values());
    if (typeof ready === "string") {
      waiting.delete(null);
      yield ready === "" ? "" : lateOf(isShared ? ofPage(ready) : ready, open);
      continue;
    }
    waiting.delete(ready.block);
    // The places of the blocks inside it are in its text, so they are sent after it.
    yield chunkOf(ready.block, ready.content, open === null ? null : open + script, isShared);
    script = "";
  }
}

function lateOf(html: string, open: string | null): string {
  return open === null ? headPart(html) : `<template>${html}</template>${open}${ADD}</script>`;
}

/** A part of the head for the client router. */
function headPart(html: string): string {
  return `<template data-rt-head>${html}</template>\n`;
}

/** What a page of a route gives the head: the client router takes it out with the page, and leaves that of the layouts. */
function ofPage(html: string): string {
  return html === "" ? "" : `<!--rt-h-->${html}<!--/rt-h-->`;
}

function chunkOf(block: Block, content: Output, start: string | null, isShared: boolean): string {
  const { id } = block;
  const taken = content.page.takeHead();
  const head = isShared ? ofPage(taken) : taken;
  const added = head === "" ? "" : `<template id="h${id}">${head}</template>`;
  // The router knows that the parser has ended an element by what is behind it.
  const swap = start === null ? "\n" : `${start}$rs(${id})</script>`;
  return `<template id="t${id}">${content.text()}</template>${added}${swap}`;
}

/** The text of `late`, if nothing outside the program has to come before it. */
async function soon(late: Late): Promise<string | null> {
  const turn = Promise.withResolvers<null>();
  const timer = setTimeout(() => turn.resolve(null), 0);
  try {
    return await Promise.race([late.whole, turn.promise]);
  } finally {
    clearTimeout(timer);
  }
}

/** Whether nothing comes after the first chunk, whose text says which blocks wait. */
function isWhole(page: Page, late: Promise<string> | null): boolean {
  return late === null && page.blocks.length === 0;
}

/** Renders the page up to where it waits, which is what its answer begins with. */
export async function opened(element: Element, { head, styles, ctx, segments }: Around): Promise<
  Opened
> {
  // One that is made for no request has all its time.
  const isStill = ctx?.isStill$ === true;
  const page = new Page(isStill && ctx?.holes$ === null, ctx);
  const output = started(element, page);
  if (output.waiting !== null) {
    await output.waiting.settled();
  }
  const known = typeof head === "string" ? head : await (isStill ? head.whole : soon(head));
  const last = (known ?? "") + headOfStyles(styles, ctx);
  const late = typeof head !== "string" && known === null ? head.whole : null;
  page.waits(late);
  const taken = segments?.keeps(0) === true ? await segments.taken() : null;
  page.hasBegun = true;
  if (taken !== null) {
    return {
      shell: `${headPart(page.takeHead() + last + styles.end)}<template data-rt-parts>${taken.html}</template>\n`,
      rest: isWhole(page, late) ? null : restOf(page, { late, open: null, isShared: false }),
      segment: taken.mark,
    };
  }
  const isShared = segments?.isShared === true;
  const shell = shellOf(output, last, styles.end, isShared);
  const open = scriptOf(ctx?.cspNonce ?? "");
  const following: Following = { late, open, isShared };
  return { shell, rest: isWhole(page, late) ? null : restOf(page, following), segment: "" };
}

/** What goes in the holes of the page of `ctx`, whose shell has gone. */
export function filled(element: Element, ctx: Ctx, segments: Segments): AsyncGenerator<
  string,
  void,
  void
> {
  const page = new Page(false, ctx);
  page.hasBegun = true;
  const output = started(element, page);
  const late = output.waiting === null ? null : nothingAfter(output.waiting);
  return restOf(page, { late, open: scriptOf(ctx.cspNonce), isShared: segments.isShared });
}

/** An empty text when what the shell has is rendered again: there may be holes inside of it. */
async function nothingAfter(shell: { settled(): Promise<void> }): Promise<string> {
  await shell.settled();
  return "";
}

/** The chunks of `page`: what is around the blocks that wait, and each one when it is ready, in any order. */
export async function* chunksOf(element: Element, page = new Page(false, null)): AsyncGenerator<
  string,
  void,
  void
> {
  yield await shellIn(element, page);
  page.hasBegun = true;
  if (page.blocks.length > 0) {
    yield* restOf(page, { late: null, open: scriptOf(page.nonce), isShared: false });
  }
}

/** The page of an answer that has gone up to its headers. Without a request it is whole, for no script of it would run. */
function answerOf(ctx: Ctx | undefined, isStream: boolean): Page {
  if (ctx === undefined) {
    return new Page(true, null, null);
  }
  const { isStill$: isStill } = ctx;
  if (!isStill) {
    forgetFlash(ctx);
  }
  // The policy has the nonce of a request only when somebody reads it before the headers go.
  const page = new Page(isStill || !isStream, ctx, ctx.cspNonce);
  page.hasBegun = true;
  return page;
}

async function* encoded(element: Element, page: Page): AsyncGenerator<Uint8Array, void, void> {
  const encoder = new TextEncoder();
  for await (const chunk of chunksOf(element, page)) {
    yield encoder.encode(chunk);
  }
}

/**
 * The answer with a page that is not of a route. With the `ctx` of the request, what waits goes after the rest of the page,
 * and its scripts run under the policy of the answer. Without it the page goes whole, and a `Script`, a `Font` or a `Form`
 * inside is an error.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * export function GET(ctx: Ctx): Response {
 *   return render(<p>Hello</p>, { ctx, status: 200 });
 * }
 * ```
 */
export function render(element: Element, options: RenderOptions = {}): Response {
  const { status = OK, stream = true, ctx } = options;
  const headers = new Headers(options.headers);
  if (!headers.has(TYPE)) {
    headers.set(TYPE, HTML_TYPE);
  }
  const page = answerOf(ctx, stream);
  return new Response(ReadableStream.from(encoded(element, page)), { status, headers });
}
