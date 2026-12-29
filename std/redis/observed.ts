// The metrics and the spans of `rt:redis` (037 FR-006), with the names of OpenTelemetry for databases.
import { HashMap } from "../collections/mod.ts";
import { metrics } from "../metrics/metrics.ts";
import { inChild } from "../trace/child.ts";
import type { AttributeValue } from "../trace/span.ts";
import { type Arg, SCRIPT, SEVERAL, TRANSACTION } from "./calls.ts";

const total = metrics.counter("rt_redis_commands_total", "Commands sent to Redis", {
  labels: ["command"],
});
const failures = metrics.counter("rt_redis_errors_total", "Calls to Redis that failed", {
  labels: ["command"],
});
const time = metrics.histogram("rt_redis_command_duration_seconds", "Time of a call to Redis", {
  labels: ["command"],
});

/** The name of what a call runs: its command, or how several go together. */
function nameOf(how: i64, all: readonly Arg[][]): string {
  if (how === SEVERAL) {
    return "PIPELINE";
  }
  if (how === TRANSACTION) {
    return "MULTI";
  }
  const [name] = all[0] ?? [];
  return how === SCRIPT || typeof name !== "string" ? "EVALSHA" : name.toUpperCase();
}

/** Runs a call to the server. The arguments of the commands may be private, so no span has them. */
export async function observed<T>(how: i64, all: readonly Arg[][], run: () => Promise<T>): Promise<
  T
> {
  const name = nameOf(how, all);
  const labels = new HashMap([["command", name]]);
  const attributes: [string, AttributeValue][] = [
    ["db.system.name", "redis"],
    ["db.operation.name", name],
  ];
  if (all.length > 1) {
    attributes.push(["db.operation.batch.size", all.length]);
  }
  total.inc(1, labels);
  try {
    return await time.time(async () => await inChild(name, "client", attributes, run), labels);
  } catch (error) {
    failures.inc(1, labels);
    throw error;
  }
}
