// The metrics of a program (`contracts/api-observability.md`).

import type { HashMap } from "../collections/mod.ts";
import { mapCores } from "../core/mod.ts";
import { scrape } from "../web/scrape.ts";
import { countCore } from "./core.ts";
import { goesDown } from "./errors.ts";
import { exposition, merged } from "./export.ts";
import { type Aggregate, type Metric, declared, families } from "./registry.ts";
import { countRequests } from "./server.ts";

/** The limits of the buckets for a time in seconds. */
const LATENCIES: readonly f64[] = [
  0.0001, 0.00025, 0.0005, 0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10,
  30, 60,
];
const MILLISECONDS = 1_000;

type Labels = HashMap<string, string>;

let madeCounter: (metric: Metric) => Counter;
let madeGauge: (metric: Metric) => Gauge;
let madeHistogram: (metric: Metric) => Histogram;

/**
 * A number that only goes up.
 * @example
 * ```ts
 * const orders = metrics.counter("example_orders_total", "The orders placed.");
 * orders.inc();
 * ```
 */
export class Counter {
  readonly #metric: Metric;

  static {
    madeCounter = (metric) => new Counter(metric);
  }

  private constructor(metric: Metric) {
    this.#metric = metric;
  }

  inc(by: i64 = 1, labels?: Labels): void {
    if (by < 0) {
      throw goesDown(this.#metric.shape.name);
    }
    this.#metric.of(labels).total += Number(by);
  }
}

/**
 * A number that goes up and down.
 * @example
 * ```ts
 * const waiting = metrics.gauge("example_waiting", "The jobs that wait.");
 * waiting.set(3);
 * ```
 */
export class Gauge {
  readonly #metric: Metric;

  static {
    madeGauge = (metric) => new Gauge(metric);
  }

  private constructor(metric: Metric) {
    this.#metric = metric;
  }

  set(v: f64, labels?: Labels): void {
    const series = this.#metric.of(labels);
    series.total = v;
    series.count = 1;
  }
}

/**
 * How many times something had each size.
 * @example
 * ```ts
 * const sizes = metrics.histogram("example_sizes_bytes", "The sizes of the files.", { buckets: [100, 1000] });
 * sizes.observe(250);
 * ```
 */
export class Histogram {
  readonly #metric: Metric;

  static {
    madeHistogram = (metric) => new Histogram(metric);
  }

  private constructor(metric: Metric) {
    this.#metric = metric;
  }

  observe(v: f64, labels?: Labels): void {
    const series = this.#metric.of(labels);
    const { buckets } = this.#metric.shape;
    let place = 0;
    while (place < buckets.length && !(v <= (buckets[place] ?? v))) {
      place += 1;
    }
    series.inBucket[place] = (series.inBucket[place] ?? 0) + 1;
    series.total += v;
    series.count += 1;
  }

  async time<T>(f: () => Promise<T>, labels?: Labels): Promise<T> {
    const start = performance.now();
    try {
      return await f();
    } finally {
      this.observe((performance.now() - start) / MILLISECONDS, labels);
    }
  }
}

/**
 * A number that only grows. Each core has its own, and Prometheus reads their sum. A name that is already there with
 * the same labels is the same counter.
 * @throws {TypeError} With the code `ERR_METRIC`, for a name or a label that Prometheus does not take, or a name that
 * another metric has.
 */
function counter(name: string, help: string, options?: { labels?: readonly string[] }): Counter {
  const labels = options?.labels ?? [];
  return madeCounter(
    declared({ name, help, kind: "counter", labels, aggregate: "sum", buckets: [] }),
  );
}

/**
 * A number that goes up and down. `aggregate` says how the values of the cores become one: their sum at first.
 * @throws {TypeError} With the code `ERR_METRIC`, as `counter` does.
 */
function gauge(
  name: string,
  help: string,
  options?: { labels?: readonly string[]; aggregate?: Aggregate },
): Gauge {
  const labels = options?.labels ?? [];
  const aggregate = options?.aggregate ?? "sum";
  return madeGauge(declared({ name, help, kind: "gauge", labels, aggregate, buckets: [] }));
}

/**
 * How many values there are up to each bound. The bounds are in seconds at first, from 100 µs to 60 s.
 * @throws {TypeError} With the code `ERR_METRIC`, as `counter` does.
 */
function histogram(
  name: string,
  help: string,
  options?: { labels?: readonly string[]; buckets?: readonly f64[] },
): Histogram {
  const labels = options?.labels ?? [];
  const buckets = options?.buckets ?? LATENCIES;
  return madeHistogram(
    declared({ name, help, kind: "histogram", labels, aggregate: "sum", buckets }),
  );
}

countCore();
countRequests();

/** The text that Prometheus reads, with the metrics of every core. */
async function collect(): Promise<string> {
  return exposition(merged(await mapCores(() => families())));
}

scrape.collect = collect;

/**
 * The counters, gauges and histograms that Prometheus reads.
 * @example
 * ```ts
 * import { HashMap } from "rt:collections";
 * const hits = metrics.counter("example_hits_total", "The hits.", { labels: ["page"] });
 * hits.inc(1, new HashMap([["page", "home"]]));
 * console.log((await metrics.collect()).includes("example_hits_total")); // true
 * ```
 */
export const metrics = { counter, gauge, histogram, collect };
