// What a service worker takes from the browser. The values are globals there, so `rtc-client` leaves the imports of this
// module out.

/** An answer of the network or of a cache. */
export interface Answer {
  readonly ok: boolean;
  readonly status: number;
  readonly headers: { get(name: string): string | null };
}

export interface Asked {
  readonly method: string;
  readonly mode: string;
  readonly url: string;
}

export interface AskedHow {
  readonly cache?: "no-cache";
  readonly credentials?: "omit";
  readonly headers?: { readonly "rt-precache": string };
  readonly redirect?: "manual";
}

export interface Cache {
  match(request: Asked | string, how?: { ignoreVary: boolean }): Promise<Answer | undefined>;
  put(url: string, answer: Answer): Promise<void>;
}

/** What the browser tells a worker, which goes on until the promise ends. */
interface Lasting {
  waitUntil(work: Promise<void>): void;
}

export interface Fetching {
  readonly request: Asked;
  /** The answer that the browser asked for while the worker started, if it did. */
  readonly preloadResponse: Promise<Answer | undefined>;
  respondWith(answer: Promise<Answer>): void;
}

export declare const caches: {
  open(name: string): Promise<Cache>;
  match(url: string): Promise<Answer | undefined>;
  keys(): Promise<string[]>;
  delete(name: string): Promise<boolean>;
};
export declare const registration: {
  readonly scope: string;
  /** Not in every browser. */
  readonly navigationPreload?: { enable(): Promise<void>; disable(): Promise<void> };
  unregister(): Promise<boolean>;
};
export declare const location: { readonly href: string };
export declare function fetch(request: Asked | string, how?: AskedHow): Promise<Answer>;
export declare function skipWaiting(): Promise<void>;
export declare function addEventListener(
  name: "install" | "activate",
  listener: (event: Lasting) => void,
): void;
export declare function addEventListener(name: "fetch", listener: (event: Fetching) => void): void;

/** What the build writes before the code of the worker. */
export declare const rtSite: {
  /** Another one for each list. */
  readonly version: string;
  /** The addresses of the files, whose names have the hash of their bytes. */
  readonly files: readonly string[];
  /** Those of the pages. */
  readonly pages: readonly string[];
  /** The one of the page that takes the place of the others without a network, or an empty text. */
  readonly offline: string;
};
