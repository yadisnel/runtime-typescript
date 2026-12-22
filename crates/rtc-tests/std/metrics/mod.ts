// The exports of `rt:metrics` as its contracts declare them, for the programs of the suites until `std/metrics` exists.

import type { HashMap } from "rt:collections";
import type { Duration } from "rt:time";

export declare function configureTelemetry(options: { serviceName?: string; otlpEndpoint?: string; protocol?: "http/protobuf" | "http/json"; sampler?: { ratio: f64 } | "always" | "never" | "parent"; resource?: HashMap<string, string>; exportInterval?: Duration }): void;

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

export declare class Span {
  setAttribute(k: string, v: string | i64 | f64 | boolean): void;
  addEvent(name: string, attributes?: HashMap<string, string | i64 | f64 | boolean>): void;
  recordError(e: Error): void;
}

export declare const metrics: {
  counter(name: string, help: string, options?: { labels?: readonly string[] }): Counter;
  gauge(name: string, help: string, options?: { labels?: readonly string[]; aggregate?: "sum" | "max" | "min" }): Gauge;
  histogram(name: string, help: string, options?: { labels?: readonly string[]; buckets?: readonly f64[] }): Histogram;
  collect(): Promise<string>;
};

export declare const trace: {
  span<T>(name: string, f: (span: Span) => Promise<T>, options?: { kind?: "internal" | "server" | "client" | "producer" | "consumer"; attributes?: HashMap<string, string | i64 | f64 | boolean> }): Promise<T>;
  current(): Span | undefined;
  inject(headers: Headers): void;
  extract(headers: Headers): SpanContext | undefined;
};

// What the contracts name and do not declare.

export interface SpanContext { readonly traceId: string; readonly spanId: string }
