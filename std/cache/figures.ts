// The metrics of the data cache (066 FR-011).
import { HashMap } from "../collections/mod.ts";
import { type Counter, metrics } from "../metrics/metrics.ts";

type Found = "hit" | "stale" | "miss";

const reads = metrics.counter("rt_cache_reads_total", "Calls of cached functions", {
  labels: ["result"],
});
export const refreshes: Counter = metrics.counter(
  "rt_cache_refreshes_total",
  "Cached results made again while the old ones were given",
);
export const evictions: Counter = metrics.counter(
  "rt_cache_evictions_total",
  "Cached results that went out for the limit of bytes",
);
export const invalidations: Counter = metrics.counter(
  "rt_cache_invalidations_total",
  "Cached results that a tag made old",
);

export function countRead(result: Found): void {
  reads.inc(1, new HashMap([["result", result]]));
}
