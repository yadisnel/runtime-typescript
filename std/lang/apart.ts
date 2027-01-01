// The timers that no program can clear.

import { timerApart } from "./native.ts";

/** Keeps the timer `id` out of those that `rt test` says that a test left. */
export function apart(id: number): void {
  timerApart(id);
}
