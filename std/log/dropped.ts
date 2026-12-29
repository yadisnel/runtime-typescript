// `rt_log_dropped_total` (053 `contracts/builtin-metrics.md`).

import { beforeExport, declared } from "../metrics/registry.ts";
import { coreId, logDropped } from "./native.ts";

const lost = declared({
  name: "rt_log_dropped_total",
  help: "Entries of the log that were not written",
  kind: "counter",
  labels: [],
  aggregate: "sum",
  buckets: [],
});

/** The count is of the whole program, so one core says it. */
export function countDropped(): void {
  if (coreId() === 0) {
    beforeExport(() => {
      lost.of(undefined).total = Number(logDropped());
    });
  }
}
