// `rt_spans_dropped_total` and `rt_error_reports_dropped_total` (053 `contracts/builtin-metrics.md`).

import { beforeExport, declared } from "../metrics/registry.ts";
import { dropped } from "./calls.ts";
import { coreId } from "./native.ts";

/** What a thread of the program sends. */
type Sent = "spans" | "reports";

const NAMES: Readonly<Record<Sent, { name: string; help: string }>> = {
  spans: { name: "rt_spans_dropped_total", help: "Spans that no collector got" },
  reports: {
    name: "rt_error_reports_dropped_total",
    help: "Reports of errors that no tracker got",
  },
};

/** The threads count for the whole program, so one core says it. */
export function countDropped(sent: Sent): void {
  const lost = declared({
    ...NAMES[sent],
    kind: "counter",
    labels: [],
    aggregate: "sum",
    buckets: [],
  });
  if (coreId() === 0) {
    beforeExport(() => {
      lost.of(undefined).total = Number(dropped()[sent]);
    });
  }
}
