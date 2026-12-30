// Makes a part of the page say what the server says of it now, without touching what is the same (067, `refresh`).
import { document, type DomElement, type DomNode, type DomText } from "./dom.ts";
import { release } from "./hydrate.ts";
import type { Part } from "./marks.ts";

const ELEMENT = 1;
const ISLAND = "rt-island";
/** What an island is, and its props. */
const OF_ISLAND = ["data-i", "data-p"];

/** Whether `node` may become `wanted`. */
function isAlike(node: DomNode, wanted: DomNode): boolean {
  if (node.nodeType !== wanted.nodeType || node.nodeType !== ELEMENT) {
    return node.nodeType === wanted.nodeType;
  }
  const [one, other] = [node as DomElement, wanted as DomElement];
  const names = one.localName === ISLAND ? OF_ISLAND : ["id"];
  return one.localName === other.localName &&
    names.every((name) => one.getAttribute(name) === other.getAttribute(name));
}

function become(node: DomElement, wanted: DomElement): void {
  for (const { name } of [...node.attributes]) {
    if (!wanted.hasAttribute(name)) {
      node.removeAttribute(name);
    }
  }
  for (const { name, value } of wanted.attributes) {
    if (node.getAttribute(name) !== value) {
      node.setAttribute(name, value);
    }
  }
}

/** Makes the nodes from `first` until `end` those from `wanted` until `last`. */
function follow(
  parent: DomNode,
  [first, end]: [DomNode | null, DomNode | null],
  [from, last]: [DomNode | null, DomNode | null],
  enter: (content: DomElement) => void,
): void {
  let node = first;
  let wanted = from;
  while (wanted !== null && wanted !== last) {
    const next = wanted.nextSibling;
    if (node === null || node === end || !isAlike(node, wanted)) {
      const content = document.createDocumentFragment();
      content.insertBefore(wanted, null);
      enter(content);
      parent.insertBefore(content, node);
    } else {
      if (node.nodeType !== ELEMENT) {
        const [text, other] = [node as DomText, wanted as DomText];
        if (text.data !== other.data) {
          text.data = other.data;
        }
      } else if ((node as DomElement).localName !== ISLAND) {
        become(node as DomElement, wanted as DomElement);
        follow(node, [node.firstChild, null], [wanted.firstChild, null], enter);
      }
      node = node.nextSibling;
    }
    wanted = next;
  }
  while (node !== null && node !== end) {
    const next = node.nextSibling;
    if (node.nodeType === ELEMENT) {
      const gone = node as DomElement;
      [gone, ...gone.querySelectorAll(ISLAND)].forEach(release);
    }
    parent.removeChild(node);
    node = next;
  }
}

/** Makes `before` say what `part` says. `enter` gets what is new before it goes in the page. */
export function morph(before: Part, part: Part, enter: (content: DomElement) => void): void {
  const { start, end } = before;
  if (start.parentNode !== null) {
    follow(start.parentNode, [start.nextSibling, end], [part.start.nextSibling, part.end], enter);
    (start as DomText).data = (part.start as DomText).data;
    (end as DomText).data = (part.end as DomText).data;
  }
}
