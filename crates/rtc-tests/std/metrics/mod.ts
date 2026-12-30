// The exports of `rt:metrics` as its contracts declare them, for the programs of the suites until `std/metrics` exists.

import type { HashMap } from "rt:collections";

export declare class Counter {
  inc(by?: i64, labels?: HashMap<string, string>): void;
}

export declare class Gauge {
  set(v: f64, labels?: HashMap<string, string>): void;
}

export declare class Histogram {
  observe(v: f64, labels?: HashMap<string, string>): void;
  time<T>(f: () => Promise<T>, labels?: HashMap<string, string>): Promise<T>;
}

export declare const metrics: {
  counter(name: string, help: string, options?: { labels?: readonly string[] }): Counter;
  gauge(name: string, help: string, options?: { labels?: readonly string[]; aggregate?: "sum" | "max" | "min" }): Gauge;
  histogram(name: string, help: string, options?: { labels?: readonly string[]; buckets?: readonly f64[] }): Histogram;
  collect(): Promise<string>;
};
