// The head of the page when the client router changes it (067 FR-003).
import { document, type DomElement, type DomNode, type DomText } from "./dom.ts";

const COMMENT = 8;
const ELEMENT = 1;
/** The comments around what the pages give the head: the rest is of the layout. */
const OPEN = "rt-h";
const CLOSE = "/rt-h";
const SHEET = "link[rel=stylesheet]";
/** What stays when its page goes: it may be of what is on the screen. */
const STAYS = `style,link[rel=modulepreload],script:not([type="application/ld+json"]),${SHEET}`;

/** What an element of the head says, without the nonce that a browser hides. */
function textOf(element: DomElement): string {
  const copy = element.cloneNode(true);
  copy.removeAttribute("nonce");
  return copy.outerHTML;
}

/** The elements that the pages gave. */
function given(): DomElement[] {
  const all: DomElement[] = [];
  let isGiven = false;
  for (let node = document.head.firstChild; node !== null; node = node.nextSibling) {
    if (node.nodeType === COMMENT) {
      const { data } = node as DomText;
      isGiven = data === OPEN || isGiven && data !== CLOSE;
    } else if (isGiven && node.nodeType === ELEMENT) {
      all.push(node as DomElement);
    }
  }
  return all;
}

function put(nodes: DomNode[]): void {
  const { head } = document;
  for (const node of [document.createComment(OPEN), ...nodes, document.createComment(CLOSE)]) {
    head.insertBefore(node, null);
  }
}

function loaded(sheet: DomElement): Promise<void> {
  return new Promise((resolve) => {
    sheet.addEventListener("load", () => resolve());
    // Without its styles the page is still a page.
    sheet.addEventListener("error", () => resolve());
  });
}

/** The head of a page that is on its way. */
export class Head {
  readonly #new: DomElement[];
  readonly #gone: DomElement[];

  constructor(content: DomElement) {
    const known = given();
    // A sheet may be at the end of the page, or of a layout.
    const texts = new Set([...known, ...document.querySelectorAll(SHEET)].map(textOf));
    const all = [...content.children];
    const wanted = new Set(all.map(textOf));
    this.#new = all.filter((element) => !texts.has(textOf(element)));
    this.#gone = known.filter((element) => !element.matches(STAYS) && !wanted.has(textOf(element)));
  }

  /** Whether it is of another build, whose code cannot be beside this one. */
  get isOfAnother(): boolean {
    return this.#new.some((element) => element.matches("script[type=module]"));
  }

  /** Loads the styles, which are there before what they are for. */
  async load(): Promise<void> {
    const styles = this.#new.filter((element) => element.matches(`style,${SHEET}`));
    if (styles.length > 0) {
      const all = styles.filter((element) => element.matches(SHEET)).map(loaded);
      put(styles);
      await Promise.all(all);
    }
  }

  /** Puts the rest in the place of that of the page before. */
  show(): void {
    this.#gone.forEach((element) => element.parentNode?.removeChild(element));
    const rest = this.#new.filter((element) => !element.matches(`style,${SHEET}`));
    if (rest.length > 0) {
      put(rest);
    }
  }
}

/** Adds what comes late, whose title goes before the one that is there. */
export function add(content: DomElement): void {
  const title = content.querySelector("title");
  if (title !== null) {
    given()
      .filter((element) => element.localName === "title")
      .forEach((element) => element.parentNode?.removeChild(element));
  }
  put([...content.children]);
}
