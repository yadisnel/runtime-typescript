// Puts in the page what the server sent of another one.
import type { Answer } from "./answers.ts";
import { document, type DomElement, type DomNode, type DomText } from "./dom.ts";
import { add, Head } from "./head.ts";
import { release, scan, TAG } from "./hydrate.ts";
import { matched, type Part, slotOf, taken } from "./marks.ts";
import { morph } from "./morph.ts";

/**
 * The `template` in the place of what waits, `s1`, whose content comes in `t1` and its head in `h1`. One of the page
 * itself may have a name as `summary`.
 */
const PLACE = /^s\d+$/;

/** The nonce of this page. */
function ownNonce(): string {
  return document.querySelector("[nonce]")?.nonce ?? "";
}

/** Makes the scripts and the styles of `content` those of this page: the ones that the server gave the nonce to. */
export function bless(content: DomElement, nonce: string): void {
  for (const node of content.querySelectorAll("script,style,template")) {
    if (node.content !== undefined) {
      bless(node.content as DomElement, nonce);
      continue;
    }
    if (nonce !== "" && node.getAttribute("nonce") === nonce) {
      node.setAttribute("nonce", ownNonce());
    }
    if (node.localName === "script") {
      // One that was parsed out of the page never runs.
      const script = document.createElement("script");
      for (const { name, value } of node.attributes) {
        script.setAttribute(name, value);
      }
      script.textContent = node.textContent;
      node.replaceWith(script);
    }
  }
}

/** The content of a `template`. */
function contentOf(template: DomElement): DomElement {
  return template.content as DomElement;
}

/** Ends the islands of what has left the page. */
export function leave(content: DomElement): void {
  for (const island of content.querySelectorAll(TAG)) {
    release(island);
  }
}

/** Puts the parts of an answer in the page. */
export class Swap {
  readonly #answer: Answer;
  readonly #watch: (content: DomElement) => void;
  /** Where the content of each thing that waits goes. */
  readonly #places = new Map<string, DomElement>();
  #head: Head | null = null;
  #parts: [part: Part, before: Part][] = [];

  /** `watch` gets each part before it goes in the page. */
  constructor(answer: Answer, watch: (content: DomElement) => void) {
    this.#answer = answer;
    this.#watch = watch;
  }

  /** Whether the page can be put in this one: it is here, and all of its parts have their places. */
  async prepare(): Promise<boolean> {
    const first = await this.#answer.next();
    const second = await this.#answer.next();
    if (first === null || second === null || this.#answer.nonce !== "" && ownNonce() === "") {
      return false;
    }
    bless(contentOf(first), this.#answer.nonce);
    const head = new Head(contentOf(first));
    const parts = matched(contentOf(second));
    if (parts === null || head.isOfAnother) {
      return false;
    }
    this.#read(contentOf(second));
    await head.load();
    this.#head = head;
    this.#parts = parts;
    return true;
  }

  /** The slot of its first part; empty when it is of a layout. */
  get slot(): string {
    const first = this.#parts[0];
    return first === undefined ? "" : slotOf(first[0]);
  }

  /** Changes the page, or only the slots of its layouts. */
  show(hasMain: boolean): void {
    this.#head?.show();
    for (const [part, before] of this.#parts) {
      if (hasMain || slotOf(part) !== "") {
        this.#put(before, taken(part));
      }
    }
  }

  /** Changes only what is another thing, so that the islands with the same props stay as they are. `kept` is a slot that stays. */
  update(kept: string): void {
    this.#head?.show();
    for (const [part, before] of this.#parts) {
      if (kept === "" || slotOf(part) !== kept) {
        morph(before, part, (content) => this.#enter(content));
      }
    }
  }

  /** Puts in its place what comes after the page has changed. */
  add(template: DomElement): void {
    const { id } = template;
    const content = contentOf(template);
    this.#read(content);
    if (!id.startsWith("t")) {
      add(content);
      return;
    }
    const start = this.#places.get(id.slice(1));
    if (start === undefined || start.parentNode === null) {
      return;
    }
    let end: DomNode = start;
    while (end.nextSibling !== null && (end as DomText).data !== `/s${id.slice(1)}`) {
      end = end.nextSibling;
    }
    this.#put({ start, end }, content);
  }

  /** Makes `content` one of this page, and finds what waits in it. */
  #read(content: DomElement): void {
    bless(content, this.#answer.nonce);
    for (const place of content.querySelectorAll("template")) {
      if (PLACE.test(place.id)) {
        this.#places.set(place.id.slice(1), place);
        // Another answer has the same names.
        place.removeAttribute("id");
      }
    }
  }

  #enter(content: DomElement): void {
    this.#watch(content);
    scan(content);
  }

  #put(before: Part, content: DomElement): void {
    const { parentNode } = before.start;
    const next = before.end.nextSibling;
    leave(taken(before));
    this.#enter(content);
    parentNode?.insertBefore(content, next);
  }
}
