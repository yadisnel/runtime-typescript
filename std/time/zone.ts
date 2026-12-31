// `TimeZone` over the database of `rt-tz`.

import { inGap, unknownZone } from "./errors.ts";
import {
  zoneCount,
  zoneFind,
  zoneInstant,
  zoneName,
  zoneNext,
  zoneOffset,
  zoneSystem,
} from "./native.ts";
import { type Timestamp, timestampOf, nanosOf } from "./timestamp.ts";

export type Disambiguation = "compatible" | "earlier" | "later" | "reject";

/** What `zoneNext` gives after the last change. */
const NEVER: i64 = 9_223_372_036_854_775_807;

let made: (place: i32) => TimeZone;
let placeOf: (zone: TimeZone) => i32;

/** The zone that a parameter names. */
export function zoneOf(zone: TimeZone | string): TimeZone {
  return typeof zone === "string" ? TimeZone.of(zone) : zone;
}

/** The seconds east of UTC of a zone at a second. */
export function offsetIn(zone: TimeZone, second: i64): i64 {
  return zoneOffset(placeOf(zone), second);
}

/** The instant at which the clocks of a zone show `local`, the first of two, or the one after them when they jump over it. */
export function usualInstantIn(zone: TimeZone, local: i64): i64 {
  return zoneInstant(placeOf(zone), local);
}

/** The instant at which the clocks of a zone show `local`, a second counted as in UTC. `shown` is its text. */
export function instantIn(
  zone: TimeZone,
  local: i64,
  disambiguation: Disambiguation,
  shown: () => string,
): i64 {
  const place = placeOf(zone);
  const found = zoneInstant(place, local);
  if (disambiguation === "compatible") {
    return found;
  }
  // The clocks jump over the time when none of their offsets gives it.
  const before = local - zoneOffset(place, found);
  if (before !== found) {
    if (disambiguation === "reject") {
      throw inGap(shown(), zone.id);
    }
    return disambiguation === "earlier" ? before : found;
  }
  const change = zoneNext(place, found);
  const again = change === NEVER ? found : local - zoneOffset(place, change);
  if (again <= found || again < change) {
    return found;
  }
  if (disambiguation === "reject") {
    throw inGap(shown(), zone.id);
  }
  return disambiguation === "earlier" ? found : again;
}

/** The first instant of the day whose midnight would be `local`. */
export function dayStart(zone: TimeZone, local: i64): i64 {
  const place = placeOf(zone);
  const found = zoneInstant(place, local);
  const before = local - zoneOffset(place, found);
  // The clocks jump over midnight: the day starts at the change.
  return before === found ? found : zoneNext(place, before);
}

/**
 * A time zone, by its name in the IANA database.
 * @example
 * ```ts
 * const madrid = TimeZone.of("Europe/Madrid");
 * console.log(madrid.offsetAt(Timestamp.parse("2026-01-10T00:00:00Z"))); // 3600
 * ```
 */
export class TimeZone {
  readonly #place: i32;
  readonly id: string;

  static {
    made = (place) => new TimeZone(place);
    placeOf = (zone) => zone.#place;
  }

  static readonly UTC: TimeZone = TimeZone.of("UTC");

  private constructor(place: i32) {
    this.#place = place;
    this.id = zoneName(place);
  }

  static of(id: string): TimeZone {
    const place = zoneFind(id);
    if (place < 0) {
      throw unknownZone(id);
    }
    return made(place);
  }

  static system(): TimeZone {
    return made(zoneSystem());
  }

  static ids(): string[] {
    const all: string[] = [];
    const count = zoneCount();
    for (let place: i32 = 0; place < count; place += 1) {
      all.push(zoneName(place));
    }
    return all;
  }

  offsetAt(t: Timestamp): i32 {
    return zoneOffset(this.#place, t.epochSeconds);
  }

  transitions(from: Timestamp, to: Timestamp): Timestamp[] {
    const found: Timestamp[] = [];
    // An instant with a part of a second is after a change at its second.
    const first = nanosOf(from) > 0 ? from.epochSeconds + 1 : from.epochSeconds;
    let at = zoneNext(this.#place, first - 1);
    let offset = zoneOffset(this.#place, first - 1);
    while (at !== NEVER && timestampOf(at, 0).compare(to) < 0) {
      const next = zoneOffset(this.#place, at);
      if (next !== offset) {
        found.push(timestampOf(at, 0));
      }
      offset = next;
      at = zoneNext(this.#place, at);
    }
    return found;
  }
}
