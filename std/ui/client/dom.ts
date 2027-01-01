// What the code of the browser takes from the page (`contracts/client-runtime.md`). The values are globals there, so
// `rtc-client` leaves the imports of this module out.

export interface DomNode extends EventTarget {
  readonly nodeType: number;
  readonly nextSibling: DomNode | null;
  readonly previousSibling: DomNode | null;
  readonly firstChild: DomNode | null;
  readonly lastChild: DomNode | null;
  readonly parentNode: DomNode | null;
  readonly isConnected: boolean;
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
  /** Empty when it has none. */
  readonly id: string;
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
  closest(selectors: string): DomElement | null;
  matches(selectors: string): boolean;
  cloneNode(isDeep: boolean): DomElement;
  scrollIntoView(): void;
  remove(): void;
  replaceWith(node: DomNode): void;
  readonly style: { cssText: string };
  readonly children: Iterable<DomElement>;
  readonly attributes: Iterable<{ readonly name: string; readonly value: string }>;
  /** The `nonce` that its attribute no longer shows. */
  readonly nonce?: string;
}

/** The elements whose state is not in their attributes. */
export interface DomField extends DomElement {
  value: string;
  checked: boolean;
  /** Of an option. */
  selected: boolean;
  /** Of a sound or a video. */
  muted: boolean;
}

export interface DomForm extends DomElement {
  reset(): void;
}

export interface DomDocument extends DomElement {
  readonly body: DomElement;
  readonly head: DomElement;
  readonly title: string;
  cookie: string;
  readonly readyState: string;
  readonly implementation: { createHTMLDocument(title: string): DomDocument };
  /** Runs a change of the page as a transition, in the browsers that have them. */
  readonly startViewTransition?: (change: () => void) => {
    readonly updateCallbackDone: Promise<void>;
  };
  getElementById(id: string): DomElement | null;
  createDocumentFragment(): DomElement;
  /** Every comment, in the order of the page. */
  createTreeWalker(root: DomNode, what: number): { nextNode(): DomNode | null };
  write(html: string): void;
  close(): void;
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
  unobserve(target: DomElement): void;
  disconnect(): void;
}

/** What comes from a stream of the server. */
export interface Sent {
  readonly data: string;
}

export interface Source {
  /** 2 when it does not connect again. */
  readonly readyState: number;
  addEventListener(name: string, listener: (event: Sent) => void): void;
  close(): void;
}

/** A passkey, as the browser gives it. */
export interface DomCredential {
  readonly id: string;
  readonly rawId: ArrayBuffer;
  readonly type: string;
  readonly response: {
    readonly clientDataJSON: ArrayBuffer;
    /** Of one that is new. */
    readonly attestationObject?: ArrayBuffer;
    readonly authenticatorData?: ArrayBuffer;
    readonly signature?: ArrayBuffer;
    readonly userHandle?: ArrayBuffer | null;
    getTransports?(): string[];
  };
}

export interface DomCredentials {
  create(options: { publicKey: object; signal: AbortSignal }): Promise<DomCredential | null>;
  get(options: { publicKey: object; signal: AbortSignal; mediation?: "conditional" }): Promise<
    DomCredential | null
  >;
}

export declare const document: DomDocument;
export declare const location: {
  readonly href: string;
  readonly origin: string;
  readonly pathname: string;
  readonly search: string;
  assign(url: string): void;
  replace(url: string): void;
  reload(): void;
};
export declare const history: {
  readonly state: unknown;
  scrollRestoration: "auto" | "manual";
  pushState(state: unknown, unused: string, url: string): void;
  replaceState(state: unknown, unused: string, url: string): void;
  go(delta: number): void;
};
export declare const navigator: {
  readonly connection?: { readonly saveData?: boolean; readonly effectiveType?: string };
  /** None in a page that is not of HTTPS. */
  readonly credentials?: DomCredentials;
};
/** What lasts as long as the tab. */
export declare const sessionStorage: {
  getItem(name: string): string | null;
  setItem(name: string, value: string): void;
};
/** The window, whose properties are globals. */
export declare const self: EventTarget & {
  readonly scrollX: number;
  readonly scrollY: number;
  scrollTo(x: number, y: number): void;
  matchMedia(query: string): { readonly matches: boolean };
  /** The fields of a form, with the button that sent it. */
  readonly FormData: new (form: DomElement, submitter: unknown) => FormData;
};
/** A request whose body tells how much of it has gone. */
export interface Upload extends EventTarget {
  readonly status: number;
  readonly responseText: string;
  readonly upload: {
    addEventListener(
      name: "progress",
      listener: (event: { readonly loaded: number; readonly total: number }) => void,
    ): void;
  };
  open(method: string, url: string): void;
  setRequestHeader(name: string, value: string): void;
  getResponseHeader(name: string): string | null;
  send(body: FormData): void;
}

export declare const XMLHttpRequest: new () => Upload;
export declare const EventSource: new (url: string) => Source;
export declare const IntersectionObserver: new (seen: (all: readonly Seen[]) => void) => Observer;
/** What reads and writes of an object do. */
export interface Traps {
  get(target: object, key: string | symbol): unknown;
  has(target: object, key: string | symbol): boolean;
  set(target: object, key: string | symbol, value: unknown): boolean;
  deleteProperty(target: object, key: string | symbol): boolean;
  ownKeys(target: object): readonly (string | symbol)[];
}

export declare const Proxy: new (target: object, traps: Traps) => object;
export declare const Reflect: {
  get(target: object, key: string | symbol): unknown;
  has(target: object, key: string | symbol): boolean;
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
