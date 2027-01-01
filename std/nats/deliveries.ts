// The deliveries of the runs of a task: one may come before its time, or after another process had it.
import { i32 as toI32 } from "../num/convert.ts";

/** How many milliseconds the clocks of two processes may differ. It is less than a lease. */
const SKEW = 5000;

/** What to do with a delivery of a message: to wait these milliseconds, or to run it as this attempt. */
interface Delivery {
  readonly wait: number;
  readonly attempt: i32;
}

/** What a delivery of a run whose time is `due` is at `now`; `deliveries` counts it. */
export function deliveryOf(due: number | undefined, deliveries: i64, now: number): Delivery {
  if (due === undefined) {
    return { wait: 0, attempt: toI32(deliveries) };
  }
  // The server has waited already for one that comes again, by the clock of the process that had it.
  const left = due - now;
  const wait = left > (deliveries > 1 ? SKEW : 0) ? left : 0;
  // The delivery before its time was no attempt.
  return { wait, attempt: toI32(deliveries > 1 ? deliveries - 1 : 1) };
}

/** Whether the text of a key is of the run `id`. */
export function isOfRun(text: string, id: string | undefined): boolean {
  return id !== undefined && text.endsWith(` ${id}`);
}
