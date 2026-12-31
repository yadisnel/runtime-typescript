// The parts of the page that the client router changes: two comments are around each one.
import { document, type DomElement, type DomNode, type DomText } from "./dom.ts";
import { COMMENT } from "./elements.ts";

const COMMENTS = 128;
const OPEN = "rt-s:";
const CLOSE = "/rt-s:";
/** The slot of a layout, before what it shows. */
const SLOT = /(@[^:]*:).*/;

/** The comments around a part. */
export interface Part {
  readonly start: DomNode;
  readonly end: DomNode;
}

function dataOf(node: DomNode): string {
  return node.nodeType === COMMENT ? (node as DomText).data : "";
}

/** The parts of the page by their marks, each one before those that it has inside. */
export function onScreen(): Map<string, Part> {
  const parts = new Map<string, Part>();
  const comments = document.createTreeWalker(document, COMMENTS);
  for (let node = comments.nextNode(); node !== null; node = comments.nextNode()) {
    const data = dataOf(node);
    if (data.startsWith(OPEN)) {
      const mark = data.slice(OPEN.length);
      // The place of the outer ones is before that of their content.
      parts.set(mark, { start: node, end: node });
    } else if (data.startsWith(CLOSE)) {
      const mark = data.slice(CLOSE.length);
      const part = parts.get(mark);
      if (part !== undefined) {
        parts.set(mark, { start: part.start, end: node });
      }
    }
  }
  return parts;
}

/** What the place of a part has whatever it shows. */
function placeOf(mark: string): string {
  return mark.replace(SLOT, "$1");
}

/** The place of a slot, which `part` is the content of; empty when it is that of a layout. */
export function slotOf({ start }: Part): string {
  const mark = dataOf(start);
  return mark.includes("@") ? placeOf(mark) : "";
}

/** Each part of `content` with the one that has its place in the page; null when one has none. */
export function matched(content: DomNode): [part: Part, before: Part][] | null {
  const places = new Map([...onScreen()].map(([mark, part]) => [placeOf(mark), part]));
  const all: [Part, Part][] = [];
  let node = content.firstChild;
  while (node !== null) {
    const start = node;
    const mark = dataOf(start).slice(OPEN.length);
    let end: DomNode | null = start;
    while (end !== null && dataOf(end) !== CLOSE + mark) {
      end = end.nextSibling;
    }
    const before = places.get(placeOf(mark));
    if (end === null || before === undefined) {
      return null;
    }
    all.push([{ start, end }, before]);
    node = end.nextSibling;
  }
  return all;
}

/** Takes out the nodes from `start` to `end`. */
export function taken({ start, end }: Part): DomElement {
  const held = document.createDocumentFragment();
  let node: DomNode | null = start;
  while (node !== null) {
    const next: DomNode | null = node === end ? null : node.nextSibling;
    held.insertBefore(node, null);
    node = next;
  }
  return held;
}
