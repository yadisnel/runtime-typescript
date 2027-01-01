import { apart } from "../lang/apart.ts";
import { monotonicNanos, replacedClock } from "../time/clock.ts";
import { Duration } from "../time/duration.ts";
import { addOrNull, mulOrNull, nearest } from "../time/native.ts";

const NANOS_PER_MILLI: i64 = 1_000_000;
/** The longest delay of `setTimeout`: a longer one goes in several. */
const MAX_DELAY = 2_147_483_647;
/** The end of a wait that does not fit in the clock, 292 years after its start. */
const NEVER: i64 = 9_223_372_036_854_775_807;

/** The nanoseconds of `d`, a number of milliseconds when it is one; 0 for a negative one. */
export function nanosOf(d: Duration | i64): i64 {
  const nanos = d instanceof Duration
    ? d.totalNanos
    : (mulOrNull<i64>(d, NANOS_PER_MILLI) ?? NEVER);
  return nanos < 0 ? 0 : nanos;
}

/** The time of the clock in `nanos`. */
export function timeIn(nanos: i64): i64 {
  return addOrNull<i64>(monotonicNanos(), nanos) ?? NEVER;
}

/** Leaves `_task` to itself: the core reports its error and goes on. */
function unattended(_task: Promise<void>): void {}

async function after(end: Promise<void>, f: () => void): Promise<void> {
  await end;
  f();
}

/**
 * Runs `f` when the clock is at `time`. What it gives takes it away, and frees the timer at once. One that is apart is
 * none of those that a test leaves: the program has no way to take it away.
 */
export function runAt(time: i64, f: () => void, isApart: boolean = false): () => void {
  const keep = replacedClock()?.wait;
  if (keep !== undefined) {
    // It runs in the context of who asked for it, as a timer does, and not in that of who moves the clock.
    const { promise, resolve } = Promise.withResolvers<void>();
    unattended(after(promise, f));
    return keep(time, resolve, isApart);
  }
  let id = 0;
  const wait = (): void => {
    // To the next millisecond, so that it never ends before its time.
    const left = Math.ceil(nearest<i64, f64>(time - monotonicNanos()) / 1e6);
    id = setTimeout(
      () => {
        if (monotonicNanos() < time) {
          wait();
        } else {
          f();
        }
      },
      Math.min(Math.max(left, 0), MAX_DELAY),
    );
    if (isApart) {
      apart(id);
    }
  };
  wait();
  return () => clearTimeout(id);
}
