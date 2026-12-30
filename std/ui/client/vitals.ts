// The Web Vitals of a page, as web.dev defines them, for `std/metrics/vitals.ts`. A page sends them once: the
// first time that it is hidden, since a browser may end a hidden page without a word.
import {
  document,
  type Entry,
  type EntryObserver,
  location,
  navigator,
  performance,
  PerformanceObserver,
  self,
} from "./measures.ts";

/** The longest time between two shifts of a session, and the longest session. */
const SHIFT_GAP = 1000;
const SHIFT_SESSION = 5000;
/** One of the longest interactions is left out for each of these. */
const INTERACTIONS_PER_OUTLIER = 50;
const LONGEST_KEPT = 10;
/** The shortest event that the browser tells of. */
const SHORTEST_EVENT = 40;
/** What Chromium adds to the number of each interaction. */
const INTERACTION_STEP = 7;

/** What a page sends: the times in milliseconds. */
export interface Measured {
  path: string;
  lcp?: number;
  inp?: number;
  cls?: number;
  fcp?: number;
  ttfb?: number;
}

/** The greatest sum of the shifts of a session (CLS). */
export class Shifts {
  most = 0;
  #sum = 0;
  #first = 0;
  #last = 0;

  add({ startTime, value = 0, hadRecentInput = false }: Entry): void {
    if (hadRecentInput) {
      return;
    }
    const isSame =
      this.#sum > 0 &&
      startTime - this.#last < SHIFT_GAP &&
      startTime - this.#first < SHIFT_SESSION;
    if (!isSame) {
      this.#sum = 0;
      this.#first = startTime;
    }
    this.#sum += value;
    this.#last = startTime;
    this.most = Math.max(this.most, this.#sum);
  }
}

/** The longest interactions (INP). */
export class Interactions {
  /** The longest time of each one, from the longest one on. */
  #longest: { id: number; time: number }[] = [];
  #least = Infinity;
  #greatest = 0;

  add({ interactionId = 0, duration }: Entry): void {
    if (interactionId === 0) {
      return;
    }
    this.#least = Math.min(this.#least, interactionId);
    this.#greatest = Math.max(this.#greatest, interactionId);
    const known = this.#longest.find(({ id }) => id === interactionId);
    const time = Math.max(duration, known?.time ?? 0);
    const others = this.#longest.filter(({ id }) => id !== interactionId);
    this.#longest = [...others, { id: interactionId, time }]
      .sort((a, b) => b.time - a.time)
      .slice(0, LONGEST_KEPT);
  }

  /** The time of the page, which had `count` interactions; without `count`, the numbers of the known ones say how many. */
  time(count?: number): number | undefined {
    if (this.#longest.length === 0) {
      return undefined;
    }
    const all = count ?? (this.#greatest - this.#least) / INTERACTION_STEP + 1;
    const place = Math.floor(all / INTERACTIONS_PER_OUTLIER);
    return this.#longest[Math.min(place, this.#longest.length - 1)]?.time;
  }
}

/** What the entries of the browser say of a page. */
export class Vitals {
  /** Whether the page began in front of somebody: another one paints when nobody waits. */
  readonly #isSeen: boolean;
  readonly #navigation: Entry | undefined;
  readonly #shifts = new Shifts();
  readonly #interactions = new Interactions();
  #lcp: number | undefined;
  #fcp: number | undefined;

  constructor(isSeen: boolean, navigation: Entry | undefined) {
    this.#isSeen = isSeen;
    this.#navigation = navigation;
  }

  add(type: string, entry: Entry): void {
    if (type === "layout-shift") {
      this.#shifts.add(entry);
    } else if (type === "event" || type === "first-input") {
      this.#interactions.add(entry);
    } else if (type === "largest-contentful-paint") {
      this.#lcp = this.#since(entry.startTime);
    } else if (entry.name === "first-contentful-paint") {
      this.#fcp = this.#since(entry.startTime);
    }
  }

  /** A time that counts from when the page was asked for or, when it was made before, from when it was shown. */
  #since(time: number): number {
    return Math.max(time - (this.#navigation?.activationStart ?? 0), 0);
  }

  /** What the page sends. `hasShifts` is whether the browser tells of the shifts. */
  measured(path: string, hasShifts: boolean, interactions?: number): Measured {
    const response = this.#navigation?.responseStart ?? 0;
    const inp = this.#interactions.time(interactions);
    return {
      path,
      ...(this.#isSeen && this.#lcp !== undefined ? { lcp: this.#lcp } : {}),
      ...(this.#isSeen && this.#fcp !== undefined ? { fcp: this.#fcp } : {}),
      ...(inp === undefined ? {} : { inp }),
      ...(hasShifts ? { cls: this.#shifts.most } : {}),
      // A browser that does not say when the answer began has a 0.
      ...(response > 0 ? { ttfb: this.#since(response) } : {}),
    };
  }
}

const TYPES = ["paint", "largest-contentful-paint", "layout-shift", "event", "first-input"];

/** Measures the page, and sends it to `url` when `sample`, from 0 to 1, takes it. */
export function measure(url: string, sample: number): void {
  if (typeof PerformanceObserver === "undefined" || Math.random() >= sample) {
    return;
  }
  const { pathname } = location;
  const vitals = new Vitals(
    document.visibilityState !== "hidden",
    performance.getEntriesByType("navigation")[0],
  );
  const known = TYPES.filter((type) => PerformanceObserver.supportedEntryTypes.includes(type));
  const observers = known.map((type): [string, EntryObserver] => {
    const observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        vitals.add(type, entry);
      }
    });
    observer.observe({ type, buffered: true, durationThreshold: SHORTEST_EVENT });
    return [type, observer];
  });
  let isSent = false;
  const send = (): void => {
    if (isSent) {
      return;
    }
    isSent = true;
    for (const [type, observer] of observers) {
      for (const entry of observer.takeRecords()) {
        vitals.add(type, entry);
      }
    }
    const { interactionCount } = performance;
    const measured = vitals.measured(pathname, known.includes("layout-shift"), interactionCount);
    navigator.sendBeacon(url, JSON.stringify(measured));
  };
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      send();
    }
  });
  self.addEventListener("pagehide", send);
}
