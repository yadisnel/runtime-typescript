import { monotonicNanos } from "../time/clock.ts";
import type { Duration } from "../time/duration.ts";
import { addOrNull, mulOrNull, quotientOf } from "../time/native.ts";
import { sleepUntil } from "./sleep.ts";
import { nanosOf } from "./wait.ts";

/** The shortest time between two ticks, 1 ms. */
const SHORTEST: i64 = 1_000_000;
/** A time that the clock never reaches. */
const NEVER: i64 = 9_223_372_036_854_775_807;

/**
 * Gives the number of each tick, one every `d`. The ticks that nobody was waiting for are skipped.
 * @example
 * ```ts
 * for await (const turn of interval(1)) {
 *   if (turn === 2) break;
 * }
 * ```
 */
export async function* interval(d: Duration | i64, signal?: AbortSignal): AsyncIterable<i64> {
  const asked = nanosOf(d);
  const period = asked < SHORTEST ? SHORTEST : asked;
  const start = monotonicNanos();
  let tick: i64 = 0;
  for (;;) {
    // The last tick whose time has come, or the next one. Those before it that nobody asked for are lost.
    const passed = quotientOf<i64>(monotonicNanos() - start, period);
    tick = passed > tick ? passed : tick + 1;
    const after = mulOrNull<i64>(tick, period);
    const time = after === null ? NEVER : (addOrNull<i64>(start, after) ?? NEVER);
    await sleepUntil(time, signal);
    yield tick;
  }
}
