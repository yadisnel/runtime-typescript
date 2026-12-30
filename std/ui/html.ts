// The elements of a page on the server and what they are written to (042 R2, R4).
import type { Ctx } from "../web/context.ts";
import { type Around, around, outward, within } from "./around.ts";
import { escapedText } from "./escape.ts";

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
  readonly write: (to: Output) => void;

  constructor(write: (to: Output) => void) {
    this.write = write;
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
  /** The block that it is inside of. */
  readonly parent: Block | null;
  /** Whether it is no block, but a part of the page that may go without the rest (067). */
  readonly isPart: boolean;
  content: Promise<Output> | null = null;

  constructor(id: i32, parent: Block | null, isPart = false) {
    this.id = id;
    this.parent = parent;
    this.isPart = isPart;
  }
}

/** The components around an output. */
interface Scope {
  readonly block: Block | null;
  readonly choice: Choice | null;
  readonly boundary: Handler | null;
}

/** What is known of a page while it is rendered. */
export class Page {
  /** Whether nothing is sent before everything is known, so no block has a fallback. */
  readonly isWhole: boolean;
  /** That of the request, for a page of a route. */
  readonly ctx: Ctx | null;
  /** Whether the headers of the answer have gone. */
  hasBegun = false;
  title: Output | null = null;
  /** The elements of the head by what each one is; a later one takes the place of an earlier one. */
  head: [key: string, content: Output][] = [];
  readonly blocks: Block[] = [];
  #nextId: i32 = 0;

  constructor(isWhole: boolean, ctx: Ctx | null) {
    this.isWhole = isWhole;
    this.ctx = ctx;
  }

  newId(): i32 {
    const id = this.#nextId;
    this.#nextId += 1;
    return id;
  }

  keep(key: string, content: Output): void {
    if (key !== "") {
      this.head = this.head.filter(([known]) => known !== key);
    }
    this.head.push([key, content]);
  }

  /** Takes the elements of the head that no chunk has had. */
  takeHead(): string {
    const title = this.title === null ? "" : `<title>${this.title.text()}</title>`;
    const all = title + this.head.map(([, content]) => content.text()).join("");
    this.title = null;
    this.head = [];
    return all;
  }
}

export function errorOf(thrown: unknown): Error {
  return thrown instanceof Error ? thrown : new Error(`A component threw ${String(thrown)}`);
}

/**
 * The parts of an output that are not known yet. Only a page with a component that waits has one. What a promise holds is
 * on the heap (008), so all the code that makes a promise is here: the methods of a class without objects never run, and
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
      return handler.fallback(errorOf(error));
    }
    return new Html((to) => to.join(content));
  }

  /** Makes `content`, whose parts these are, the one of `block`. */
  fill(block: Block, content: Output): void {
    block.content = contentOf(content, around());
    content.page.blocks.push(block);
  }
}

/** The content of a block when every part is known; one that fails is what the nearest `ErrorBoundary` renders. */
async function contentOf(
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
    const { block, choice, boundary } = content.scope;
    if (boundary === null) {
      throw error;
    }
    const instead = new Output(content.page, { block, choice, boundary: boundary.outer });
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
  readonly #parts: (Gap | Output | string)[] = [];

  constructor(page: Page, scope: Scope) {
    this.page = page;
    this.scope = scope;
  }

  /** An empty output for something inside this one. */
  inner(scope: Scope): Output {
    return new Output(this.page, scope);
  }

  /** Writes HTML as it is. */
  raw(html: string): void {
    this.#parts.push(html);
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
      value.write(this);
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
