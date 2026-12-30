// What `vitals.ts` and `errors.ts` take from the browser. As in `dom.ts`, the values are globals there, so `rtc-client`
// leaves the imports of this module out.

/** What a `PerformanceObserver` gives: each type of entry has some of the fields. */
export interface Entry {
  readonly startTime: number;
  readonly duration: number;
  readonly name: string;
  /** Of an event: the number of the interaction that it is a part of, 0 when it is of none. */
  readonly interactionId?: number;
  /** Of a layout shift. */
  readonly value?: number;
  readonly hadRecentInput?: boolean;
  /** Of the navigation. */
  readonly responseStart?: number;
  readonly activationStart?: number;
}

export interface EntryList {
  getEntries(): readonly Entry[];
}

export interface EntryObserver {
  observe(options: { type: string; buffered: boolean; durationThreshold?: number }): void;
  takeRecords(): readonly Entry[];
}

export interface PageError extends Event {
  readonly error?: unknown;
}

export interface PageRejection extends Event {
  readonly reason?: unknown;
}

export declare const PerformanceObserver: {
  new (seen: (list: EntryList) => void): EntryObserver;
  readonly supportedEntryTypes: readonly string[];
};
export declare const performance: {
  getEntriesByType(type: string): readonly Entry[];
  /** How many interactions the page has had, in the browsers that count them. */
  readonly interactionCount?: number;
};
export declare const document: EventTarget & { readonly visibilityState: string };
export declare const location: { readonly pathname: string };
export declare const navigator: { sendBeacon(url: string, data: string): boolean };
export declare const self: EventTarget;
