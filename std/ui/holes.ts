// The holes of a page with a shell: the `Suspense` whose content is of each request. The shell has what they
// show meanwhile, and the server renders the page again for a request to send only what goes in them.
import { i32 } from "../num/convert.ts";
import { isOfRequest, PageHoles } from "../web/no_request.ts";
import { around as values } from "./around.ts";
import type { SuspenseProps } from "./control.ts";
import { Block, contentOf, type Element, Html, type Output } from "./html.ts";

/** A hole by its place in the page, with the number that its marks have. */
export class Holes extends PageHoles {
  /** The first number that no part of the shell has. */
  nextId: i32;
  readonly #ids: Map<string, i32>;
  /** What goes in the holes, once the page has begun to render it. */
  rest: AsyncGenerator<string, void, void> | null = null;

  private constructor(isShell: boolean, nextId: i32, ids: Map<string, i32>) {
    super(isShell);
    this.nextId = nextId;
    this.#ids = ids;
  }

  /** Those of a shell that is to be made. */
  static ofShell(): Holes {
    return new Holes(true, 0, new Map());
  }

  /** Those that `text` wrote. */
  static read(text: string): Holes {
    const [nextId = "", ...holes] = text.split(" ");
    const ids = holes.map((hole): [string, i32] => {
      const [id = "", path = ""] = hole.split(":");
      return [path, i32.parse(id)];
    });
    return new Holes(false, i32.parse(nextId), new Map(ids));
  }

  get isEmpty(): boolean {
    return this.#ids.size === 0;
  }

  text(): string {
    return [String(this.nextId), ...[...this.#ids].map(([path, id]) => `${id}:${path}`)].join(" ");
  }

  /** Writes a `Suspense` that is in no hole. */
  write(to: Output, props: SuspenseProps): void {
    // Both renders make the same outputs in the same order, so that what is inside has the same place.
    const around = to.inner(to.scope);
    if (this.isShell) {
      const content = around.inner(to.scope);
      around.later(this.#shown(around, content, props));
    } else {
      this.#fill(around, props);
    }
    to.join(around);
  }

  /** What the shell has in the place of a `Suspense`: its content, or the marks of a hole. */
  async #shown(around: Output, content: Output, { children, fallback }: SuspenseProps): Promise<
    Element
  > {
    try {
      content.element(children);
      if (content.waiting !== null) {
        await content.waiting.settled();
      }
      return new Html((to) => to.join(content));
    } catch (error) {
      if (!isOfRequest(error)) {
        throw error;
      }
    }
    // The request renders it again, with what it puts in the head.
    content.leaveOut();
    const id = around.page.newId();
    this.#ids.set(around.path(), id);
    return new Html((to) => {
      to.raw(`<template id="s${id}"></template>`);
      to.element(fallback);
      to.raw(`<!--/s${id}-->`);
    });
  }

  /** Renders what goes in a hole, or looks for the holes that are inside of what the shell has. */
  #fill(around: Output, { children }: SuspenseProps): void {
    const id = this.#ids.get(around.path());
    if (id === undefined) {
      const same = around.inner(around.scope);
      same.element(children);
      around.join(same);
      return;
    }
    const block = new Block(id);
    const content = around.inner(around.scope);
    content.isInHole = true;
    block.content = contentOf(content, values(), () => content.element(children));
    content.page.waits(block.content);
    content.page.blocks.push(block);
  }
}
