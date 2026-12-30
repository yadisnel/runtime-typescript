// The exports of `rt:trace` as its contracts declare them, for the programs of the suites until `std/trace` exists.

import type { HashMap } from "rt:collections";
import type { Duration } from "rt:time";

export declare function configureTelemetry(options: { serviceName?: string; otlpEndpoint?: string; protocol?: "http/protobuf" | "http/json"; sampler?: { ratio: f64 } | "always" | "never" | "parent"; resource?: HashMap<string, string>; exportInterval?: Duration }): void;

export declare class Span {
  setAttribute(k: string, v: string | i64 | f64 | boolean): void;
  addEvent(name: string, attributes?: HashMap<string, string | i64 | f64 | boolean>): void;
  recordError(e: Error): void;
}

export declare const trace: {
  span<T>(name: string, f: (span: Span) => Promise<T>, options?: { kind?: "internal" | "server" | "client" | "producer" | "consumer"; attributes?: HashMap<string, string | i64 | f64 | boolean> }): Promise<T>;
  current(): Span | undefined;
  inject(headers: Headers): void;
  extract(headers: Headers): SpanContext | undefined;
};

// What the contracts name and do not declare.

export interface SpanContext { readonly traceId: string; readonly spanId: string }
