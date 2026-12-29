// `rt_spans_dropped_total` (053 `contracts/builtin-metrics.md`).

import { beforeExport, declared } from "../metrics/registry.ts";
import { dropped } from "./calls.ts";
import { coreId } from "./native.ts";

const lost = declared({
  name: "rt_spans_dropped_total",
  help: "Spans that no collector got",
  kind: "counter",
  labels: [],
  aggregate: "sum",
  buckets: [],
});

/** The exporter counts for the whole program, so one core says it. */
export function countDropped(): void {
  if (coreId() === 0) {
    beforeExport(() => {
      lost.of(undefined).total = Number(dropped());
    });
  }
}
