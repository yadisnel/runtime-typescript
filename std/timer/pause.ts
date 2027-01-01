import type { Duration } from "../time/duration.ts";
import { sleep, sleepUntil } from "./sleep.ts";
import { nanosOf, timeIn } from "./wait.ts";

/** Waits for `d`, or until `signal` is aborted, which is no error. */
export async function pause(d: Duration, signal: AbortSignal): Promise<void> {
  await unlessAborted(sleep(d, signal), signal);
}

/** As `pause`, for what the library does by itself: a test that runs meanwhile has not left its timer. */
export async function pauseApart(d: Duration, signal: AbortSignal): Promise<void> {
  await unlessAborted(sleepUntil(timeIn(nanosOf(d)), signal, true), signal);
}

async function unlessAborted(wait: Promise<void>, signal: AbortSignal): Promise<void> {
  try {
    await wait;
  } catch (error) {
    if (!signal.aborted) {
      throw error;
    }
  }
}
