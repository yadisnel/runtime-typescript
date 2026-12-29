import { metrics } from "rt:metrics";

// The metrics that every program has. Their values depend on the machine, so only what is always true is here.

const NAMES = [
  "rt_arena_bytes_per_request",
  "rt_blocking_queue_length",
  "rt_core_pinned",
  "rt_gc_collections_total",
  "rt_gc_pause_seconds",
  "rt_heap_allocations_per_request",
  "rt_heap_bytes",
  "rt_heap_live_bytes",
  "rt_reactor_stalls_total",
  "rt_reactor_tasks_total",
];

export async function run(): Promise<string> {
  const lines = (await metrics.collect()).split("\n");
  const kinds = NAMES.map((name) => lines.find((line) => line.startsWith(`# TYPE ${name} `)) ?? `no ${name}`);
  const heap = lines.find((line) => line.startsWith("rt_heap_bytes{core=\"0\"} ")) ?? "";
  const collections = lines.filter((line) => line.startsWith("rt_gc_collections_total{"))
    .map((line) => line.slice(0, line.lastIndexOf(" ")));
  const buckets = lines.filter((line) => line.startsWith("rt_heap_allocations_per_request_bucket")).length;
  const first = lines.find((line) => line.startsWith("rt_gc_pause_seconds_bucket")) ?? "";
  return [
    ...kinds,
    `the heap has bytes: ${Number.parseFloat(heap.slice(heap.lastIndexOf(" ") + 1)) > 0}`,
    ...collections,
    `${buckets} buckets`,
    first.slice(0, first.lastIndexOf(" ")),
  ].join("\n");
}
