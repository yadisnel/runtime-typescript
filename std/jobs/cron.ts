// The times of a cron schedule in a time zone (044 FR-019), in seconds since the epoch.

import { unknownZone } from "../time/errors.ts";
import { badCron } from "./errors.ts";
import { zoneCron, zoneFind } from "./native.ts";

/** What `zoneCron` gives after the last run, and for a text that is not a schedule. */
const NEVER: i64 = 9_223_372_036_854_775_807;
const NO_SCHEDULE: i64 = -9_223_372_036_854_775_808;
/** The first stretch before an instant in which its last run is looked for. */
const STRETCH: i64 = 3600;

export class Cron {
  readonly text: string;
  readonly timezone: string;
  readonly #zone: i32;

  constructor(text: string, timezone: string) {
    this.text = text;
    this.timezone = timezone;
    this.#zone = zoneFind(timezone);
    if (this.#zone < 0) {
      throw unknownZone(timezone);
    }
    if (zoneCron(this.#zone, text, 0) === NO_SCHEDULE) {
      throw badCron(text);
    }
  }

  /** The first run after `second`. */
  after(second: i64): i64 | undefined {
    const next = zoneCron(this.#zone, this.text, second);
    return next === NEVER ? undefined : next;
  }

  /** The runs after `from` and up to `to`, in order. */
  *between(from: i64, to: i64): Generator<i64> {
    let next = this.after(from);
    while (next !== undefined && next <= to) {
      yield next;
      next = this.after(next);
    }
  }

  /** The last run after `from` and up to `to`. It is looked for from the end, in stretches twice as long each time. */
  lastBetween(from: i64, to: i64): i64 | undefined {
    let stretch = STRETCH;
    while (from < to) {
      const isWhole = to - from <= stretch;
      let last: i64 | undefined = undefined;
      for (const run of this.between(isWhole ? from : to - stretch, to)) {
        last = run;
      }
      if (last !== undefined || isWhole) {
        return last;
      }
      stretch *= 2;
    }
    return undefined;
  }
}
