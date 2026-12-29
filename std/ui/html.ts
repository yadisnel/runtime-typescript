// The elements of a page on the server and what they are written to (042 R2, R4).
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
  | readonly Element[]
  | Promise<Element>;

/** An element, which JSX and `unsafeHTML` make. */
export class Html {
  readonly write: (to: Output) => void;

  constructor(write: (to: Output) => void) {
    this.write = write;
  }
}

/** What a component gives to those inside it: a value of a context, the state of a `Switch` or an error handler. */
export class Around {
  readonly key: object;
  readonly value: unknown;
  readonly outer: Around | null;

  constructor(key: object, value: unknown, outer: Around | null) {
    this.key = key;
    this.value = value;
    this.outer = outer;
  }
}

/** The nearest one of `key`. */
export function nearest(around: Around | null, key: object): Around | null {
  let one = around;
  while (one !== null && one.key !== key) {
    one = one.outer;
  }
  return one;
}

/** The content of a `Suspense` that waits. */
export interface Block {
  readonly id: i32;
  /** The block that it is inside of. */
  readonly parent: Block | null;
  readonly content: Promise<Output>;
}

/** What is known of a page while it is rendered. */
export class Page {
  /** Whether nothing is sent before everything is known, so no block has a fallback. */
  readonly isWhole: boolean;
  title: Output | null = null;
  /** The elements of the head by what each one is; a later one takes the place of an earlier one. */
  head: [key: string, content: Output][] = [];
  readonly blocks: Block[] = [];
  #nextId: i32 = 0;

  constructor(isWhole: boolean) {
    this.isWhole = isWhole;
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

/** A place of the page whose content is not known yet. */
class Gap {
  content: Output | null = null;
}

/** A part of a page, in the order in which it is read. */
export class Output {
  readonly page: Page;
  readonly around: Around | null;
  readonly block: Block | null;
  readonly #parts: (Gap | Output | string)[] = [];
  readonly #waiting: Promise<void>[] = [];
  /** The end of the parts of an output that nobody reads. */
  #left: Promise<unknown> | null = null;

  constructor(page: Page, around: Around | null, block: Block | null) {
    this.page = page;
    this.around = around;
    this.block = block;
  }

  /** An empty output for something inside this one. */
  inner(around: Around | null): Output {
    return new Output(this.page, around, this.block);
  }

  /** Writes HTML as it is. */
  raw(html: string): void {
    this.#parts.push(html);
  }

  /** Puts another output here. */
  join(content: Output): void {
    this.#parts.push(content);
    this.wait(content);
  }

  /** Is ready only when `content` is, which goes in another place. */
  wait(content: Output): void {
    this.#waiting.push(...content.#waiting);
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
    } else if (value instanceof Promise) {
      this.#later(value);
    } else {
      for (const one of value) {
        this.element(one);
      }
    }
  }

  #later(value: Promise<Element>): void {
    const gap = new Gap();
    this.#parts.push(gap);
    const content = this.inner(this.around);
    const fill = async (): Promise<void> => {
      content.element(await value);
      await content.settled();
      gap.content = content;
    };
    this.#waiting.push(fill());
  }

  /** Whether every part is known. */
  get isReady(): boolean {
    return this.#waiting.length === 0;
  }

  /** Settled when every part is known. */
  async settled(): Promise<void> {
    await Promise.all(this.#waiting);
  }

  /** Leaves out what is written here: nobody will know how its parts ended. */
  abandon(): void {
    this.#left = Promise.allSettled(this.#waiting);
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
