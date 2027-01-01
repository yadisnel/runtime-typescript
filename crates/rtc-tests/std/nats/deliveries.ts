// The messages of a task that come before their time and again, and the key of a run. `e2e/tests/tasks.rs` has the server.
// @std: nats/deliveries

import { deliveryOf, isOfRun } from "rt:nats/deliveries";

function shown(due: number | undefined, deliveries: i64, now: number): string {
  const { wait, attempt } = deliveryOf(due, deliveries, now);
  return wait > 0 ? `waits ${wait}` : `attempt ${attempt}`;
}

export function run(): string {
  return [
    "no time to wait for",
    shown(undefined, 1, 0),
    shown(undefined, 3, 0),
    "a run in a minute",
    shown(60_000, 1, 0),
    shown(60_000, 2, 60_000),
    shown(60_000, 3, 61_000),
    "a process whose clock is 80 ms late",
    shown(60_000, 2, 59_920),
    "one that ended before it said to wait",
    shown(600_000, 2, 30_000),
    "a run whose time had come",
    shown(60_000, 1, 70_000),
    "keys",
    isOfRun("added 7", "7"),
    isOfRun("adding 1735600000000 7", "7"),
    isOfRun("added 17", "7"),
    isOfRun("added 7", undefined),
  ].join("\n");
}
