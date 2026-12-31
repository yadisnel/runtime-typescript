// The parts of a page that its layouts and their slots make, which the client router changes one by one.
import { elementAt } from "../lang/native.ts";
import { type Element, Html, type Output } from "./html.ts";

/** What the browser says after its marks when no page may intercept the one of the address. */
const PLAIN = "!";

/** What the compiler writes of a layout: the mark of its file, and how many values of the path are of its folder; -1 for all. */
export type LayoutMark = readonly [file: string, values: i32];

/** What a layout gets for one of its slots. */
export interface SlotPart {
  readonly name: string;
  /** The mark of the file of its page; empty without a page. */
  readonly page: string;
  readonly content: Element;
}

/** The content of a layout or of one of its slots, once it is rendered. */
class Part {
  readonly mark: string;
  /** How many layouts are around the one that it is of. */
  readonly at: i32;
  readonly content: Output;

  constructor(mark: string, at: i32, content: Output) {
    this.mark = mark;
    this.at = at;
    this.content = content;
  }

  text(): string {
    return `<!--rt-s:${this.mark}-->${this.content.text()}<!--/rt-s:${this.mark}-->`;
  }
}

/** The text of some values of a path. A comment and a list with commas may have it. */
function joined(values: readonly string[]): string {
  return values.map((value) => `/${encodeURIComponent(value)}`).join("");
}

/** The marks of `layouts` for a path with `values`; an empty one has nothing that tells it from others. */
function marksOf(layouts: readonly LayoutMark[], values: readonly string[] | null): string[] {
  return layouts.map(([file, count]) => {
    if (count === 0) {
      return file;
    }
    return values === null ? "" : file + joined(count < 0 ? values : values.slice(0, count));
  });
}

/** Whether a browser with the parts `known` has `layouts`, of a path with `values`, on the screen. */
export function hasLayouts(
  known: readonly string[],
  layouts: readonly LayoutMark[],
  values: readonly string[],
): boolean {
  const marks = marksOf(layouts, values);
  const own = known.filter((mark) => !mark.includes("@"));
  // The browser asks for the page of the address itself.
  return !own.includes(PLAIN) && marks.every((mark, at) => own.at(at) === mark);
}

/** The parts of a page that a request asks for: those that the browser does not have. */
export class Segments {
  /** The marks that the browser has. */
  readonly #known: readonly string[];
  /** Those of the layouts around the page, from the outside in; an empty one has nothing that tells it from others. */
  #layouts: readonly string[] = [];
  /** What the marks of the slots end with. */
  #address = "";
  /** How many of the first layouts stay on the screen: they are rendered, and only what changes in them goes. */
  #kept: i32 = 0;
  /** The slot of the last layout that is all that goes; empty when the rest goes too. */
  #only = "";
  /** The parts of the layouts that stay. */
  #parts: Part[] = [];

  constructor(known: readonly string[]) {
    this.#known = known;
  }

  /** The layouts around the page, whose path has `values`. Those from `fixed` on are made again each time. */
  among(
    layouts: readonly LayoutMark[],
    fixed: i32,
    values: readonly string[] | null,
    search: string,
  ): void {
    this.#layouts = marksOf(layouts, values);
    this.#address = joined(values ?? []) + (search === "" ? "" : `?${encodeURIComponent(search)}`);
    const known = this.#known.filter((mark) => !mark.includes("@"));
    let kept: i32 = 0;
    while (kept < fixed && this.#markOf(kept) !== "" && known.at(kept) === this.#markOf(kept)) {
      kept += 1;
    }
    this.#kept = kept;
  }

  /** Only what the slot `name` of the last layout shows goes, for the rest of the page is of another address. */
  beside(name: string): void {
    this.#only = name;
  }

  /** Whether the page has a layout that another page may have too. */
  get isShared(): boolean {
    return this.#layouts.some((mark) => mark !== "");
  }

  #markOf(at: i32): string {
    return elementAt(this.#layouts, at);
  }

  /** Whether the layout with `at` around it stays on the screen. */
  keeps(at: i32): boolean {
    return at < this.#kept;
  }

  /** An error page takes the place of what the layout with `within` others around it is in. */
  replaced(within: i32): void {
    if (within < this.#kept) {
      this.#kept = within;
    }
  }

  /** What the layout with `at` around it gets for `children`. */
  content(at: i32, children: Element): Element {
    const mark = this.#markOf(at);
    return mark === "" ? children : this.#marked(mark, at, children);
  }

  /** What it gets for `slot`. */
  slot(at: i32, { name, page, content }: SlotPart): Element {
    const mark = this.#markOf(at);
    if (mark === "") {
      return content;
    }
    return this.#marked(`${mark}@${name}:${page === "" ? "" : page + this.#address}`, at, content);
  }

  #marked(mark: string, at: i32, children: Element): Element {
    return new Html((to) => {
      if (!this.keeps(at)) {
        to.raw(`<!--rt-s:${mark}-->`);
        to.element(children);
        to.raw(`<!--/rt-s:${mark}-->`);
        return;
      }
      const content = to.inner(to.scope);
      this.#parts.push(new Part(mark, at, content));
      content.element(children);
      to.join(content);
    });
  }

  /** The parts that the browser needs, when the page is rendered; none when it needs the whole page. */
  async taken(): Promise<Taken | null> {
    const last = this.#kept - 1;
    const only = this.#only;
    if (only !== "" && this.#kept < this.#layouts.length) {
      // The page of an error is outside the slot.
      return null;
    }
    const isMain = (part: Part): boolean =>
      part.at === last &&
      (
        only === ""
          ? !part.mark.includes("@")
          : part.mark.startsWith(`${this.#markOf(last)}@${only}:`)
      );
    const isNew = (part: Part): boolean =>
      only === "" && part.at <= last && part.mark.includes("@") && !this.#known.includes(part.mark);
    const parts = this.#parts.filter((part) => isMain(part) || isNew(part));
    if (last < 0 || !parts.some(isMain)) {
      return null;
    }
    try {
      await Promise.all(parts.map(({ content }) => content.waiting?.settled()));
    } catch {
      // Something around the part has the error, and the whole page has it.
      return null;
    }
    return { mark: this.#markOf(last), html: parts.map((part) => part.text()).join("") };
  }
}

/** The parts of a page that go in its place. */
interface Taken {
  /** The mark of the layout whose content changes. */
  readonly mark: string;
  readonly html: string;
}
