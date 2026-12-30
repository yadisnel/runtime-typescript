// The metrics of the heap, the reactor and the build (053 `contracts/builtin-metrics.md`). `answer` of
// `crates/rt-std-http/src/figures.rs` says the order of what is read here.

import { HashMap } from "../collections/mod.ts";
import { Call } from "../lang/calls.ts";
import { programSetting } from "../log/native.ts";
import { requestModule } from "../web/native.ts";
import { Reader } from "./reader.ts";
import { beforeExport, declared } from "./registry.ts";

const FIGURES: i64 = 22;
const MICROSECONDS = 1_000_000;

/**
 * A histogram of native code, whose bucket `n` has the values under 2^n that are not in the one before. `first` and `last`
 * are the buckets with a limit of their own: the first one has also what is under it.
 */
interface Powers {
  readonly name: string;
  readonly help: string;
  readonly first: f64;
  readonly last: f64;
  /** How many of what native code counts are one of the metric. */
  readonly unit: f64;
}

/** From 7 microseconds to 16.8 seconds. */
const PAUSES: Powers = {
  name: "rt_gc_pause_seconds",
  help: "Time that the program waited for the collector",
  first: 3,
  last: 24,
  unit: MICROSECONDS,
};
/** From 255 bytes to 1 GiB. */
const ARENAS: Powers = {
  name: "rt_arena_bytes_per_request",
  help: "Bytes of the objects that a request had in its arenas",
  first: 8,
  last: 30,
  unit: 1,
};
const OBJECTS: Powers = {
  name: "rt_heap_allocations_per_request",
  help: "Objects that a request had in the heap",
  first: 0,
  last: 20,
  unit: 1,
};

function set(
  name: string,
  help: string,
  kind: "counter" | "gauge",
  labels: readonly [string, string][],
  value: f64,
  aggregate: "sum" | "max" = "sum",
): void {
  const names = labels.map(([label]) => label);
  const series = declared({ name, help, kind, labels: names, aggregate, buckets: [] }).of(
    new HashMap(labels),
  );
  series.total = value;
  series.count = 1;
}

function readPowers(
  from: Reader,
  size: f64,
  powers: Powers,
  labels: readonly [string, string][],
): void {
  const { name, help, first, last, unit } = powers;
  const buckets: f64[] = [];
  for (let at = first; at <= last; at += 1) {
    buckets.push((2 ** at - 1) / unit);
  }
  const names = labels.map(([label]) => label);
  const series = declared({
    name,
    help,
    kind: "histogram",
    labels: names,
    aggregate: "sum",
    buckets,
  }).of(new HashMap(labels));
  series.total = from.number() / unit;
  series.count = 0;
  for (const at of series.inBucket.keys()) {
    series.inBucket[at] = 0;
  }
  for (let at = 0; at < size; at += 1) {
    const count = from.number();
    const to = Math.min(Math.max(at - first, 0), buckets.length);
    series.inBucket[to] = (series.inBucket[to] ?? 0) + count;
    series.count += count;
  }
}

function read(from: Reader): void {
  const core: [string, string] = ["core", `${from.number()}`];
  set("rt_core_pinned", "Whether the core has a CPU of its own", "gauge", [core], from.number());
  set("rt_reactor_tasks_total", "Tasks that the core has run", "counter", [core], from.number());
  set(
    "rt_reactor_stalls_total",
    "Times that a task held the core for too long",
    "counter",
    [core],
    from.number(),
  );
  set(
    "rt_blocking_queue_length",
    "Blocking calls that wait for a thread",
    "gauge",
    [],
    from.number(),
  );
  for (const kind of ["minor", "major"]) {
    const labels: [string, string][] = [["kind", kind], core];
    set("rt_gc_collections_total", "Collections that ended", "counter", labels, from.number());
  }
  set("rt_heap_bytes", "Bytes of the objects of the heap", "gauge", [core], from.number());
  set(
    "rt_heap_live_bytes",
    "Bytes of the objects that the last collection left",
    "gauge",
    [core],
    from.number(),
  );
  const size = from.number();
  readPowers(from, size, PAUSES, [["kind", "minor"]]);
  readPowers(from, size, PAUSES, [["kind", "major"]]);
  readPowers(from, size, ARENAS, []);
  readPowers(from, size, OBJECTS, []);
  const domains = from.number();
  const ends = from.number();
  const help = "When the certificate of the domain ends, in seconds since 1970";
  for (let at = 0; at < domains; at += 1) {
    const domain: [string, string] = ["domain", from.text()];
    set("rt_tls_cert_expiry_seconds", help, "gauge", [domain], ends, "max");
  }
}

/** Says which program this is. One that `rt build` did not make has no version. */
function sayBuild(): void {
  const version = programSetting("package.version");
  if (version === "") {
    return;
  }
  const labels: [string, string][] = [
    ["version", version],
    ["rt", programSetting("build.rt")],
    ["target", programSetting("build.target")],
    ["mode", programSetting("build.mode") || "release"],
  ];
  const series = declared({
    name: "rt_build_info",
    help: "The version of the program and how it was built",
    kind: "gauge",
    labels: labels.map(([label]) => label),
    aggregate: "max",
    buckets: [],
  }).of(new HashMap(labels));
  series.total = 1;
  series.count = 1;
}

/** Brings the metrics of the core up to date each time that they are exported. */
export function countCore(): void {
  sayBuild();
  beforeExport(() => {
    const call = new Call(requestModule(), FIGURES).number(0);
    call.now();
    read(new Reader(call));
    call.end();
  });
}
