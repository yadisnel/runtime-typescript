// What the JSX of an island calls: `crates/rtc-client/src/jsx.rs` writes the calls. The first time, each one
// takes the node that the server wrote; after that, and on a page without it, it makes the node.
import { declaration, isAttribute, safeUrls, safeValue } from "../escape.ts";
import type { StyleProperties } from "../style.ts";
import { document, type DomElement, type DomField, type DomNode, type DomText } from "./dom.ts";
import { fail } from "./failures.ts";
import { isChanged } from "./kept.ts";
import { effect, Mismatch, onCleanup, untrack } from "./signals.ts";

export const ELEMENT = 1;
const TEXT = 3;
export const COMMENT = 8;
/** The comments around a value. */
const START = "[";
const END = "]";
const SVG = "http://www.w3.org/2000/svg";

/** An element of JSX: what puts its nodes in the page. */
export class View {
  readonly mount: (to: Place) => void;

  constructor(mount: (to: Place) => void) {
    this.mount = mount;
  }
}

/** An element that is another one when what `read` reads changes. */
export class Live extends View {
  constructor(read: () => Element) {
    super((to) => child(to, read));
  }
}

export type Element =
  | View
  | string
  | number
  | bigint
  | boolean
  | null
  | undefined
  | readonly Element[];

export type AttributeValue = string | number | bigint | boolean | null | undefined;

function mismatch(expected: string, found: DomNode | null): Mismatch {
  return new Mismatch(expected, described(found));
}

function described(node: DomNode | null): string {
  if (node === null) {
    return "nothing";
  }
  return node.nodeType === ELEMENT
    ? `<${(node as DomElement).localName}>`
    : `"${node.textContent ?? ""}"`;
}

/** Where the next node goes: before `next`, or `next` itself when the server wrote it. */
export class Place {
  readonly parent: DomNode;
  readonly isWritten: boolean;
  next: DomNode | null;

  constructor(parent: DomNode, next: DomNode | null, isWritten: boolean) {
    this.parent = parent;
    this.next = next;
    this.isWritten = isWritten;
  }

  add(node: DomNode): void {
    this.parent.insertBefore(node, this.next);
  }

  /** The next node that the server wrote, of type `type`. */
  take(type: number, expected: string): DomNode {
    const node = this.next;
    if (node === null || node.nodeType !== type) {
      throw mismatch(expected, node);
    }
    this.next = node.nextSibling;
    return node;
  }

  /** The comment `data`, which the server wrote or which goes here. */
  mark(data: string): DomText {
    if (!this.isWritten) {
      const made = document.createComment(data);
      this.add(made);
      return made;
    }
    const node = this.take(COMMENT, `<!--${data}-->`) as DomText;
    if (node.data !== data) {
      throw mismatch(`<!--${data}-->`, node);
    }
    return node;
  }
}

/** The node that what runs now goes in: the calls of the components and the values of an island. */
let around: DomNode | null = null;

export function host(): DomNode | null {
  return around;
}

/** Runs `f`, whose components go in `node`. */
export function inside<T>(node: DomNode | null, f: () => T): T {
  const outer = around;
  around = node;
  try {
    return f();
  } finally {
    around = outer;
  }
}

export function element(mount: (to: Place) => void): View {
  return new View(mount);
}

function made(parent: DomNode, tag: string): DomElement {
  const outer = parent.nodeType === ELEMENT ? parent as DomElement : null;
  const isInside =
    outer !== null && outer.namespaceURI === SVG && outer.localName !== "foreignObject";
  return tag === "svg" || isInside
    ? document.createElementNS(SVG, tag)
    : document.createElement(tag);
}

/** The element `tag`, and where what is inside goes. */
export function open(to: Place, tag: string): Place {
  if (!to.isWritten) {
    const node = made(to.parent, tag);
    to.add(node);
    return new Place(node, null, false);
  }
  const node = to.take(ELEMENT, `<${tag}>`) as DomElement;
  if (node.localName !== tag) {
    throw mismatch(`<${tag}>`, node);
  }
  return new Place(node, node.firstChild, true);
}

/** Checks that the server wrote nothing else inside. */
export function close(inside: Place): void {
  if (inside.isWritten && inside.next !== null) {
    throw mismatch("nothing", inside.next);
  }
}

/** A text that does not change. */
export function text(to: Place, data: string): void {
  putText(to, data);
}

/** Puts `value` at `to`. */
export function put(to: Place, value: Element): void {
  if (value === null || value === undefined || typeof value === "boolean" || value === "") {
    return;
  }
  if (value instanceof View) {
    value.mount(to);
  } else if (typeof value === "object") {
    for (const one of value) {
      put(to, one);
    }
  } else {
    putText(to, String(value));
  }
}

/** Texts that follow one another are one node when the server writes them. */
function putText(to: Place, data: string): void {
  if (!to.isWritten) {
    to.add(document.createTextNode(data));
    return;
  }
  const node = to.take(TEXT, `"${data}"`) as DomText;
  if (!node.data.startsWith(data)) {
    throw mismatch(`"${data}"`, node);
  }
  if (node.data.length > data.length) {
    const left = document.createTextNode(node.data.slice(data.length));
    node.data = data;
    to.parent.insertBefore(left, to.next);
    to.next = left;
  }
}

function isText(value: Element): boolean {
  return typeof value === "string" && value !== "" ||
    typeof value === "number" ||
    typeof value === "bigint";
}

/** Takes out what is between two nodes. */
export function clear(start: DomNode, end: DomNode): void {
  const parent = start.parentNode;
  let node = start.nextSibling;
  while (parent !== null && node !== null && node !== end) {
    const next = node.nextSibling;
    parent.removeChild(node);
    node = next;
  }
}

/** Puts `value` where the server wrote it. An error there means that the server wrote something else. */
function take(to: Place, value: Element): void {
  try {
    untrack(() => put(to, value));
  } catch (error) {
    throw error instanceof Mismatch ? error : new Mismatch("something else", String(error));
  }
}

/** A value, which is put again each time that what it reads changes. */
export function child(to: Place, read: () => Element): void {
  const start = to.mark(START);
  // What the server did not write goes before the end, which is there first.
  let end = to.isWritten ? null : to.mark(END);
  let hadText = false;
  effect(() => {
    const { nextSibling, parentNode } = start;
    const value = inside(parentNode, read);
    const isPlain = isText(value);
    if (end === null) {
      take(to, value);
      end = to.mark(END);
    } else if (isPlain && hadText && nextSibling !== null) {
      (nextSibling as DomText).data = String(value);
    } else if (parentNode !== null) {
      const last = end;
      clear(start, last);
      untrack(() => put(new Place(parentNode, last, false), value));
    }
    hadText = isPlain;
  });
}

function written(value: Element): string {
  if (
    value === null || value === undefined || typeof value === "boolean" || value instanceof View
  ) {
    return "";
  }
  return typeof value === "object" ? value.map(written).join("") : String(value);
}

/** The text of an element that holds nothing else. */
export function texts(inside: Place, read: () => Element): void {
  const node = inside.parent;
  let last = inside.isWritten ? node.textContent : null;
  effect(() => {
    const value = written(read());
    if (value !== last) {
      node.textContent = value;
      last = value;
    }
  });
  inside.next = null;
}

/** What a component gives. Its own reads do not run it again: the ones of its elements do. */
export function component(to: Place, call: () => Element): void {
  const given = inside(to.parent, () => untrack(call));
  if (given instanceof Live) {
    put(to, given);
    return;
  }
  to.mark(START);
  untrack(() => put(to, given));
  to.mark(END);
}

export function write(node: DomElement, name: string, value: AttributeValue): void {
  if (name === "value" || name === "checked") {
    const field = node as DomField;
    if (name === "checked") {
      field.checked = value === true;
    } else if (field.value !== String(value ?? "")) {
      field.value = String(value ?? "");
    }
  }
  if (value === null || value === undefined || value === false) {
    node.removeAttribute(name);
  } else {
    node.setAttribute(name, value === true ? "" : String(value));
  }
}

/** An attribute that `true` leaves without a value and `false` leaves out. */
export function attribute(inside: Place, name: string, read: () => AttributeValue): void {
  if (!isAttribute(name)) {
    return;
  }
  const node = inside.parent as DomElement;
  // `tell` says it to the island, once it listens.
  let isKept = inside.isWritten && (name === "value" || name === "checked") && isChanged(node);
  effect(() => {
    const value = read();
    if (isKept) {
      isKept = false;
    } else {
      write(node, name, value);
    }
  });
}

/** An attribute that does not change: the server wrote it. */
export function fixed(inside: Place, name: string, value: string): void {
  if (!inside.isWritten) {
    (inside.parent as DomElement).setAttribute(name, value);
  }
}

/** An attribute whose `true` and `false` are texts. */
export function truth(inside: Place, name: string, read: () => AttributeValue): void {
  attribute(inside, name, () => {
    const value = read();
    return typeof value === "boolean" ? String(value) : value;
  });
}

/** An attribute that holds a URL. */
export function url(inside: Place, name: string, read: () => AttributeValue): void {
  attribute(inside, name, () => {
    const value = read();
    return typeof value === "string" ? safeValue(name, value) : value;
  });
}

/** An attribute that holds a list of URLs, each with its width or its density: `srcset`. */
export function urls(inside: Place, name: string, read: () => AttributeValue): void {
  attribute(inside, name, () => {
    const value = read();
    return typeof value === "string" ? safeUrls(value) : value;
  });
}

export function style(
  inside: Place,
  read: () => string | StyleProperties | null | undefined,
): void {
  attribute(inside, "style", () => {
    const value = read();
    if (value === null || value === undefined || typeof value === "string") {
      return value;
    }
    let all = "";
    for (const [name, given] of Object.entries(value)) {
      if (given !== null && given !== undefined) {
        all += declaration(name, given);
      }
    }
    return all === "" ? null : all;
  });
}

/** Listens to the event `name` with the function that `read` gives then. */
export function on(
  inside: Place,
  name: string,
  read: () => ((event: Event) => void) | null | undefined,
): void {
  const listener = (event: Event): void => {
    try {
      untrack(() => read()?.(event));
    } catch (error) {
      fail(inside.parent as DomElement, error as Error);
    }
  };
  inside.parent.addEventListener(name, listener);
  onCleanup(() => inside.parent.removeEventListener(name, listener));
}
