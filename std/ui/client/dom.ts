// What the code of the browser takes from the page (043 `contracts/client-runtime.md`). The values are globals there, so
// `rtc-client` leaves the imports of this module out.

export interface DomNode extends EventTarget {
  readonly nodeType: number;
  readonly nextSibling: DomNode | null;
  readonly previousSibling: DomNode | null;
  readonly firstChild: DomNode | null;
  readonly lastChild: DomNode | null;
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
  /** What a `template` holds. */
  readonly content?: DomNode;
  getAttribute(name: string): string | null;
  setAttribute(name: string, value: string): void;
  removeAttribute(name: string): void;
  hasAttribute(name: string): boolean;
  querySelector(selectors: string): DomElement | null;
  querySelectorAll(selectors: string): Iterable<DomElement>;
}

/** The elements whose state is not in their attributes. */
export interface DomField extends DomElement {
  value: string;
  checked: boolean;
}

export interface DomDocument extends DomElement {
  readonly body: DomElement;
  readonly cookie: string;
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

/** What comes from a stream of the server. */
export interface Sent {
  readonly data: string;
}

export interface Source {
  addEventListener(name: string, listener: (event: Sent) => void): void;
  close(): void;
}

export declare const document: DomDocument;
export declare const location: { assign(url: string): void; reload(): void };
export declare const EventSource: new (url: string) => Source;
export declare const IntersectionObserver: new (seen: (all: readonly Seen[]) => void) => Observer;
/** What reads and writes of an object do. */
export interface Traps {
  get(target: object, key: string | symbol): unknown;
  set(target: object, key: string | symbol, value: unknown): boolean;
  deleteProperty(target: object, key: string | symbol): boolean;
  ownKeys(target: object): readonly (string | symbol)[];
}

export declare const Proxy: new (target: object, traps: Traps) => object;
export declare const Reflect: {
  get(target: object, key: string | symbol): unknown;
  set(target: object, key: string | symbol, value: unknown): boolean;
  deleteProperty(target: object, key: string | symbol): boolean;
  ownKeys(target: object): readonly (string | symbol)[];
};
export declare const requestIdleCallback: ((run: () => void) => number) | undefined;
export declare function reportError(error: Error): void;
/** `import(url)`, which `rtc-client` writes in its place. */
export declare function importModule(url: string): Promise<Record<string, unknown>>;
/** Whether the build is of the development mode: a literal in its place. */
export declare const isDevelopment: boolean;
