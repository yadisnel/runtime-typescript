// The metrics of a core: each core adds to its own numbers, and nothing is shared until they are exported.

import type { HashMap } from "../collections/mod.ts";
import { badMetric } from "./errors.ts";

type MetricKind = "counter" | "gauge" | "histogram";
export type Aggregate = "sum" | "max" | "min";

/** What a metric is, which is the same on every core. */
interface Shape {
  readonly name: string;
  readonly help: string;
  readonly kind: MetricKind;
  readonly labels: readonly string[];
  readonly aggregate: Aggregate;
  /** The upper limits of the buckets of a histogram, in order. */
  readonly buckets: readonly f64[];
}

/** The numbers of a metric for one value of each label. */
export interface Series {
  readonly values: readonly string[];
  /** The value of a counter or of a gauge, or the sum of what a histogram saw. */
  total: f64;
  /** How many times a histogram saw something. */
  count: f64;
  /** How many of them are in each bucket and in none of the ones before; the last place is for what is over them all. */
  readonly inBucket: f64[];
}

/** A metric with its numbers, as it goes from one core to another. */
export interface Family {
  readonly shape: Shape;
  readonly series: Series[];
}

const METRIC_NAME = /^[a-zA-Z_:][a-zA-Z0-9_:]*$/;
const LABEL_NAME = /^(?!__)[a-zA-Z_][a-zA-Z0-9_]*$/;
/** The label that the buckets of a histogram have. */
const LIMIT_LABEL = "le";
/** Goes between the values of the labels in the key of a series. */
const BETWEEN = "\u{0}";

/** The key of a series. Two lists of values never have the same one. */
export function keyOf(values: readonly string[]): string {
  const [only] = values;
  if (values.length === 1 && only !== undefined) {
    return only;
  }
  return values.some((value) => value.includes(BETWEEN))
    ? JSON.stringify(values)
    : values.join(BETWEEN);
}

function check(shape: Shape): void {
  if (!METRIC_NAME.test(shape.name)) {
    throw badMetric(`"${shape.name}" is not the name of a metric`);
  }
  for (const [at, label] of shape.labels.entries()) {
    const isTaken = shape.kind === "histogram" && label === LIMIT_LABEL;
    if (!LABEL_NAME.test(label) || isTaken || shape.labels.indexOf(label) !== at) {
      throw badMetric(`"${label}" cannot be a label of "${shape.name}"`);
    }
  }
  for (const [at, limit] of shape.buckets.entries()) {
    if (!Number.isFinite(limit) || (at > 0 && limit <= (shape.buckets[at - 1] ?? limit))) {
      throw badMetric(`The buckets of "${shape.name}" are finite numbers that go up`);
    }
  }
}

function isSame(one: Shape, other: Shape): boolean {
  const { labels, buckets } = other;
  return one.kind === other.kind &&
    one.aggregate === other.aggregate &&
    one.labels.length === labels.length &&
    one.labels.every((label, at) => label === labels[at]) &&
    one.buckets.length === buckets.length &&
    one.buckets.every((limit, at) => limit === buckets[at]);
}

/** The metric of a name on this core. */
export class Metric {
  readonly shape: Shape;
  readonly #series = new Map<string, Series>();
  /** The numbers of a metric without labels. */
  readonly #only: Series | undefined;

  constructor(shape: Shape) {
    this.shape = shape;
    this.#only = shape.labels.length === 0 ? this.#made("", []) : undefined;
  }

  /** The numbers for some labels, which are those that the metric declares. */
  of(labels: HashMap<string, string> | undefined): Series {
    if (this.#only !== undefined && (labels === undefined || labels.size === 0)) {
      return this.#only;
    }
    const names = this.shape.labels;
    const values: string[] = [];
    for (const name of names) {
      const value = labels?.get(name);
      if (value === undefined) {
        throw badMetric(`"${this.shape.name}" needs a value for the label "${name}"`);
      }
      values.push(value);
    }
    if (labels !== undefined && labels.size !== names.length) {
      throw badMetric(`"${this.shape.name}" has only the labels it declares: ${names.join(", ")}`);
    }
    const key = keyOf(values);
    return this.#series.get(key) ?? this.#made(key, values);
  }

  #made(key: string, values: readonly string[]): Series {
    const { buckets, kind } = this.shape;
    const inBucket: f64[] = kind === "histogram" ? [...buckets.map(() => 0), 0] : [];
    const series = { values, total: 0, count: 0, inBucket };
    this.#series.set(key, series);
    return series;
  }

  family(): Family {
    return { shape: this.shape, series: [...this.#series.values()] };
  }
}

const metrics = new Map<string, Metric>();
/** What brings some metrics up to date before they are exported. */
const updates: (() => void)[] = [];

/** The metric of a shape. A name that is already there is the same metric, if its shape is the same. */
export function declared(shape: Shape): Metric {
  const own = metrics.get(shape.name);
  if (own !== undefined) {
    if (!isSame(own.shape, shape)) {
      throw badMetric(`"${shape.name}" is already another metric`);
    }
    return own;
  }
  check(shape);
  const metric = new Metric(shape);
  metrics.set(shape.name, metric);
  return metric;
}

/** Calls `update` on this core each time that the metrics are exported. */
export function beforeExport(update: () => void): void {
  updates.push(update);
}

/** The metrics of this core. */
export function families(): Family[] {
  for (const update of updates) {
    update();
  }
  return [...metrics.values()].map((metric) => metric.family());
}
