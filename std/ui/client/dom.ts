// What the code of the browser takes from the page (043 `contracts/client-runtime.md`). The values are globals there, so
// `rtc-client` leaves the imports of this module out.

export interface DomNode extends EventTarget {
  readonly nodeType: number;
  readonly nextSibling: DomNode | null;
  readonly firstChild: DomNode | null;
  readonly parentNode: DomNode | null;
  textContent: string | null;
  insertBefore(node: DomNode, child: DomNode | null): DomNode;
  removeChild(child: DomNode): DomNode;
}

/** A text or a comment. */
export interface DomText extends DomNode {
  data: string;
}

export interface DomElement extends DomNode {
  readonly localName: string;
  readonly namespaceURI: string | null;
  readonly outerHTML: string;
  innerHTML: string;
  getAttribute(name: string): string | null;
  setAttribute(name: string, value: string): void;
  removeAttribute(name: string): void;
  hasAttribute(name: string): boolean;
  querySelectorAll(selectors: string): Iterable<DomElement>;
}

/** The elements whose state is not in their attributes. */
export interface DomField extends DomElement {
  value: string;
  checked: boolean;
}

export interface DomDocument extends DomElement {
  createElement(tag: string): DomElement;
  createElementNS(namespace: string | null, tag: string): DomElement;
  createTextNode(data: string): DomText;
  createComment(data: string): DomText;
}

export interface Seen {
  readonly isIntersecting: boolean;
  readonly target: DomElement;
}

export interface Observer {
  observe(target: DomElement): void;
  disconnect(): void;
}

export declare const document: DomDocument;
export declare const IntersectionObserver: new (seen: (all: readonly Seen[]) => void) => Observer;
export declare const requestIdleCallback: ((run: () => void) => number) | undefined;
export declare function reportError(error: Error): void;
