import type { Duration } from "../time/duration.ts";
import { sleep } from "./sleep.ts";

/** Waits for `d`, or until `signal` is aborted, which is no error. */
export async function pause(d: Duration, signal: AbortSignal): Promise<void> {
  try {
    await sleep(d, signal);
  } catch (error) {
    if (!signal.aborted) {
      throw error;
    }
  }
}
