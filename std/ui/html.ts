// The elements of a page on the server and what they are written to.
import type { Ctx } from "../web/context.ts";
import { type Around, around, outward, within } from "./around.ts";
import { escapedText, escapedValue } from "./escape.ts";
import { Holes } from "./holes.ts";
import { BASE_PATH } from "./routes.ts";

/** The name of the `meta` with what a form that the browser sent itself left. */
const LEFT = "rt-left";
/** What the title of a page is kept by. */
export const TITLE = "title";
/** The same for the script that starts the islands. */
export const SCRIPT = "script";

export type Element =
  | Html
  | string
  | number
  | bigint
  | i64
  | u64
  | boolean
  | null
  | undefined
  | readonly Element[];

/** What goes inside a tag: an element, or the promise of one, which an `async` component gives. */
export type Child = Element | Promise<Element> | readonly Child[];

/** An element, which JSX and `unsafeHTML` make. */
export class Html {
  /** Private, so that no writer of the library is taken for an element: one that waits would move the page to the heap. */
  readonly #write: (to: Output) => void;

  constructor(write: (to: Output) => void) {
    this.#write = write;
  }

  /** Writes `element` in `to`. */
  static write(element: Html, to: Output): void {
    element.#write(to);
  }
}

/** The state of a `Switch`. */
export class Choice {
  isMade = false;
}

/** What an `ErrorBoundary` renders for an error. */
export class Handler {
  readonly fallback: (error: Error) => Element;
  /** The one around it. */
  readonly outer: Handler | null;
  /** How many values of contexts are around it. */
  readonly depth: i32;

  constructor(fallback: (error: Error) => Element, outer: Handler | null, depth: i32) {
    this.fallback = fallback;
    this.outer = outer;
    this.depth = depth;
  }
}

/** The content of a `Suspense` that waits. */
export class Block {
  readonly id: i32;
  content: Promise<Output> | null = null;

  constructor(id: i32) {
    this.id = id;
  }
}

/** The components around an output. */
interface Scope {
  readonly choice: Choice | null;
  readonly boundary: Handler | null;
}

function noNonce(): Error {
  const error = new Error(
    "A script or a style of a page of `render` needs the nonce of its request: `render(page, { ctx })`",
  );
  error.code = "ERR_UI_CONTEXT";
  return error;
}

/** What is known of a page while it is rendered. */
export class Page {
  /** Whether nothing is sent before everything is known, so no block has a fallback. */
  readonly isWhole: boolean;
  /** That of the request; none for a page that is of no request. */
  readonly ctx: Ctx | null;
  /** Whether the headers of the answer have gone. */
  hasBegun = false;
  /** Those of a page with a shell. */
  readonly holes: Holes | null;
  /** The elements of the head by what each one is; a later one takes the place of an earlier one. */
  #head: (readonly [key: string, content: Output])[] = [];
  /** The blocks whose places are in what was written, and whose content is still to be sent. */
  readonly blocks: Block[] = [];
  /** The module that the islands start with, once one is written. */
  #script = "";
  /** The modules of the islands that the browser loads at once. */
  readonly #modules: string[] = [];
  /** What the head has told of a form. */
  #left = "";
  /** What the head has of them already. */
  #sent = 0;
  #nextId: i32 = 0;
  /** The nonce when it is not that of `ctx`; `null` when the page is an answer to a request that nobody has given. */
  readonly #nonce: string | null | undefined;
  /** The locale of its texts when no request says it. */
  readonly locale: string;

  constructor(isWhole: boolean, ctx: Ctx | null, nonce?: string | null, locale = "") {
    this.locale = locale;
    this.isWhole = isWhole;
    this.ctx = ctx;
    this.#nonce = nonce;
    const holes = ctx?.holes$;
    this.holes = holes instanceof Holes ? holes : null;
    this.#nextId = this.holes?.nextId ?? 0;
  }

  /** The nonce that the policy of the page has for its scripts and its styles; empty for a page without a policy. */
  get nonce(): string {
    if (this.#nonce === null) {
      throw noNonce();
    }
    return this.#nonce ?? this.ctx?.cspNonce ?? "";
  }

  /** The module that the islands start with, empty without them, and the ones that the browser loads at once. */
  get code(): [script: string, modules: readonly string[]] {
    return [this.#script, this.#modules];
  }

  /** Whether the shell that the browser has gives `content` already. */
  #isInShell(content: Output): boolean {
    return this.holes?.isShell === false && !content.isInHole;
  }

  /** Tells the request that `content` goes in the page when it is ready. */
  waits(content: Promise<unknown> | null): void {
    if (content !== null) {
      this.ctx?.served$.onPart?.(content);
    }
  }

  newId(): i32 {
    const id = this.#nextId;
    this.#nextId += 1;
    if (this.holes?.isShell === true) {
      this.holes.nextId = this.#nextId;
    }
    return id;
  }

  /** Puts `content` in the head, in the place of what `key` had; an empty one has no other like it. */
  keep(key: string, content: Output): void {
    if (!this.#isInShell(content)) {
      this.#head.push([key, content]);
    }
  }

  /** Puts `html`, which something of `from` needs, in the head, in the place of what `key` had. */
  write(key: string, html: string, from: Output): void {
    const output = new Output(this, { choice: null, boundary: null });
    output.isInHole = from.isInHole;
    output.raw(html);
    this.keep(key, output);
  }

  /** Runs the module `url`, which starts the islands of `from` and follows its links. */
  script(url: string, from: Output): void {
    if (this.#script === "" && !this.#isInShell(from)) {
      this.#script = url;
      const base = BASE_PATH === "" ? "" : ` data-b="${BASE_PATH}"`;
      this.write(SCRIPT, `<script type="module" src="${url}"${base}></script>`, from);
    }
  }

  /** Loads the module `url` of an island of `from` before the script asks for it. */
  preload(url: string, from: Output): void {
    if (!this.#modules.includes(url) && !this.#isInShell(from)) {
      this.#modules.push(url);
    }
  }

  /** What a form left, for a page with code that asks for it. */
  #takeLeft(): string {
    // The shell of a page with holes may have its script.
    const hasCode = this.#script !== "" || this.holes?.isShell === false;
    const left = this.ctx === null || !hasCode ? "" : this.ctx.left$;
    if (left === this.#left) {
      return "";
    }
    this.#left = left;
    return `<meta name="${LEFT}" content="${escapedValue(left)}">`;
  }

  /** Takes the elements of the head that are known and that no chunk has had. */
  taken(): (readonly [key: string, content: Output])[] {
    const shown = this.#head.filter(([, content]) => !content.isLeftOut());
    this.#head = shown.filter(([, content]) => !content.isKnown());
    const known = shown.filter(([, content]) => content.isKnown());
    return known.filter(([key], place) =>
      key === "" || known.findLastIndex(([other]) => other === key) === place);
  }

  /** The HTML of the elements of the head that no chunk has had. What waits goes with the chunk that has it. */
  takeHead(): string {
    const taken = this.taken();
    const titles = taken.filter(([key]) => key === TITLE);
    const others = taken.filter(([key]) => key !== TITLE);
    // A copy of the ones that are left would be on the heap: the server makes copies of lists too, and keeps them.
    let modules = "";
    for (let place = this.#sent; place < this.#modules.length; place += 1) {
      modules += `<link rel="modulepreload" href="${this.#modules[place]}">`;
    }
    this.#sent = this.#modules.length;
    const head = [...titles, ...others].map(([, content]) => content.text()).join("");
    return head + modules + this.#takeLeft();
  }
}

export function errorOf(thrown: unknown): Error {
  return thrown instanceof Error ? thrown : new Error(`A component threw ${String(thrown)}`);
}

/**
 * The parts of an output that are not known yet. Only a page with a component that waits has one. What a promise holds is
 * on the heap, so all the code that makes a promise is here: the methods of a class without objects never run, and
 * a page that waits for nothing is in the arena of its request.
 */
class Waiting {
  readonly #parts: Promise<void>[];
  /** The end of the parts of an output that nobody reads. */
  #left: Promise<unknown> | null = null;

  constructor(part: Promise<void>) {
    this.#parts = [part];
  }

  /** Waits for the parts of `other` too. */
  include(other: Waiting): void {
    this.#parts.push(...other.#parts);
  }

  /** Settled when every part is known. */
  async settled(): Promise<void> {
    await Promise.all(this.#parts);
  }

  /** Leaves the parts out: nobody will know how they ended. */
  abandon(): void {
    this.#left = Promise.allSettled(this.#parts);
  }

  /** Writes in `to` the output `content`, whose parts these are, or what `handler` renders when one fails. */
  recover(to: Output, content: Output, handler: Handler): void {
    to.later(this.#recovered(content, handler));
  }

  async #recovered(content: Output, handler: Handler): Promise<Element> {
    try {
      await this.settled();
    } catch (error) {
      content.leaveOut();
      return handler.fallback(errorOf(error));
    }
    return new Html((to) => to.join(content));
  }

  /** Makes `content`, whose parts these are, the one of `block`. */
  fill(block: Block, content: Output): void {
    block.content = contentOf(content, around());
    // Nobody waits for the content of a block that is left out.
    this.#left = Promise.allSettled([block.content]);
  }
}

/** The content of a block when every part is known; one that fails is what the nearest `ErrorBoundary` renders. */
export async function contentOf(
  content: Output,
  values: Around | null,
  start: () => void = () => {},
): Promise<Output> {
  try {
    start();
    if (content.waiting !== null) {
      await content.waiting.settled();
    }
    return content;
  } catch (error) {
    content.leaveOut();
    const { choice, boundary } = content.scope;
    if (boundary === null) {
      throw error;
    }
    const instead = content.instead({ choice, boundary: boundary.outer });
    const outer = outward(values, boundary.depth);
    // What it renders may throw too, which is for the one around it.
    return await contentOf(instead, outer, () =>
      within(outer, () => instead.element(boundary.fallback(errorOf(error)))));
  }
}

/** A place of the page whose content is not known yet. */
class Gap {
  content: Output | null = null;
}

/** A part of a page, in the order in which it is read. */
export class Output {
  readonly page: Page;
  readonly scope: Scope;
  /** What is not known yet; none when every part is. */
  waiting: Waiting | null = null;
  /** Whether the browser finds here the nodes of an island: each value is between two comments. */
  isIsland = false;
  /** Whether it goes in a hole of a page with a shell. */
  isInHole = false;
  readonly #parts: (Block | Gap | Output | string)[] = [];
  /** The one that it is inside of, and its place among those of that one. */
  readonly #outer: Output | null;
  readonly #place: i32;
  /** How many there are inside this one. */
  #count: i32 = 0;
  /** Whether something else takes its place, because a part of it failed. */
  #isOut = false;

  constructor(page: Page, scope: Scope, outer: Output | null = null, place: i32 = 0) {
    this.page = page;
    this.scope = scope;
    this.#outer = outer;
    this.#place = place;
  }

  /** An empty output for something inside this one. */
  inner(scope: Scope): Output {
    this.#count += 1;
    return this.#like(new Output(this.page, scope, this, this.#count));
  }

  /** An empty output that takes the place of this one. */
  instead(scope: Scope): Output {
    return this.#like(new Output(this.page, scope, this.#outer, this.#place));
  }

  #like(content: Output): Output {
    content.isIsland = this.isIsland;
    content.isInHole = this.isInHole;
    return content;
  }

  /** Something else takes the place of this output: the head has nothing of it. */
  leaveOut(): void {
    this.#isOut = true;
  }

  /** Whether the page does not have this output, or one that it is inside of. */
  isLeftOut(): boolean {
    return this.#isOut || this.#outer?.isLeftOut() === true;
  }

  /** Whether every part is known. */
  isKnown(): boolean {
    return this.#parts.every((part) => {
      if (part instanceof Output) {
        return part.isKnown();
      }
      return !(part instanceof Gap) || part.content?.isKnown() === true;
    });
  }

  /** The places of this output and of those around it, which are the same each time that the page is rendered. */
  path(): string {
    return this.#outer === null ? "" : `${this.#outer.path()}.${this.#place}`;
  }

  /** Starts a value that may change in the browser. */
  open(): void {
    if (this.isIsland) {
      this.raw("<!--[-->");
    }
  }

  /** Ends it. */
  close(): void {
    if (this.isIsland) {
      this.raw("<!--]-->");
    }
  }

  /** Writes HTML as it is. */
  raw(html: string): void {
    this.#parts.push(html);
  }

  /** Puts here the place of `block`. */
  place(block: Block): void {
    this.#parts.push(block);
  }

  /** Puts another output here. */
  join(content: Output): void {
    this.#parts.push(content);
    this.wait(content.waiting);
  }

  /** Is ready only when `other` is. */
  wait(other: Waiting | null): void {
    if (other === null) {
      return;
    }
    if (this.waiting === null) {
      this.waiting = other;
    } else {
      this.waiting.include(other);
    }
  }

  element(value: Element): void {
    if (value === null || value === undefined || typeof value === "boolean") {
      return;
    }
    if (typeof value === "string") {
      this.raw(escapedText(value));
    } else if (typeof value === "number" || typeof value === "bigint") {
      this.raw(String(value));
    } else if (value instanceof Html) {
      Html.write(value, this);
    } else {
      for (const one of value) {
        this.element(one);
      }
    }
  }

  /** Writes here what `value` gives, when it is settled. */
  later(value: Promise<Element>): void {
    const gap = new Gap();
    this.#parts.push(gap);
    const content = this.inner(this.scope);
    const values = around();
    const fill = async (): Promise<void> => {
      const given = await value;
      within(values, () => content.element(given));
      if (content.waiting !== null) {
        await content.waiting.settled();
      }
      gap.content = content;
    };
    this.wait(new Waiting(fill()));
  }

  /** The HTML, when every part is known. */
  text(): string {
    const all: string[] = [];
    this.#into(all);
    return all.join("");
  }

  #into(all: string[]): void {
    for (const part of this.#parts) {
      if (typeof part === "string") {
        all.push(part);
      } else if (part instanceof Output) {
        part.#into(all);
      } else if (part instanceof Block) {
        all.push(`<template id="s${part.id}"></template>`);
        this.page.blocks.push(part);
      } else {
        const { content } = part;
        if (content !== null) {
          content.#into(all);
        }
      }
    }
  }
}

/** The element that writes `value` when it is settled. */
export function waiting(value: Child): Html {
  return new Html((to) => writeChild(to, value));
}

function writeChild(to: Output, value: Child): void {
  if (value instanceof Promise) {
    to.later(value);
  } else if (value === null || typeof value !== "object" || value instanceof Html) {
    to.element(value);
  } else {
    for (const one of value) {
      writeChild(to, one);
    }
  }
}
