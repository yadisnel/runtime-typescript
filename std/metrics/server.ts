// The metrics of the server (033 FR-012, 053 `contracts/builtin-metrics.md`). Each core counts its requests in
// `crates/rt-std-http/src/traffic.rs`, whose `answer` says the order of what is read here.

import { HashMap } from "../collections/mod.ts";
import { Call } from "../lang/calls.ts";
import { requestModule } from "../web/native.ts";
import { Reader } from "./reader.ts";
import { type Metric, beforeExport, declared } from "./registry.ts";

const TRAFFIC: i64 = 21;
const MICROSECONDS = 1_000_000;
const CLASSES: readonly string[] = ["1xx", "2xx", "3xx", "4xx", "5xx"];
/** The names of the protocols of the connections, as ALPN has them, in the order of their numbers. */
const PROTOCOLS: readonly string[] = ["http/1.1", "h2"];
/** What a client of HTTP/2 does that ends its connection or its stream, in the order of `Abuse` in `rt-http-proto`. */
const ABUSES: readonly string[] = [
  "resets",
  "pings",
  "settings",
  "window_updates",
  "others",
  "continuations",
  "fields",
  "stalls",
];
/** After the limits of the buckets: the connections of each protocol, the streams, the abuses and the rows. */
const AFTER_LIMITS: readonly i64[] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

function counter(name: string, help: string, labels: readonly string[]): Metric {
  return declared({ name, help, kind: "counter", labels, aggregate: "sum", buckets: [] });
}

function readOpen(from: Reader): void {
  const connections = declared({
    name: "rt_http_connections_open",
    help: "Connections of clients that are open",
    kind: "gauge",
    labels: ["protocol"],
    aggregate: "sum",
    buckets: [],
  });
  for (const protocol of PROTOCOLS) {
    const series = connections.of(new HashMap([["protocol", protocol]]));
    series.total = from.number();
    series.count = 1;
  }
  const streams = declared({
    name: "rt_http_streams_open",
    help: "Requests of HTTP/2 whose answer has not ended",
    kind: "gauge",
    labels: [],
    aggregate: "sum",
    buckets: [],
  }).of(undefined);
  streams.total = from.number();
  streams.count = 1;
}

function readAbuses(from: Reader): void {
  const abuses = counter(
    "rt_http2_abuse_total",
    "Connections and streams of HTTP/2 that the server ended for what their client did",
    ["kind"],
  );
  for (const kind of ABUSES) {
    abuses.of(new HashMap([["kind", kind]])).total = from.number();
  }
}

/** Reads the numbers of the requests of a route with a method. Gives the bytes of their answers. */
function readRow(from: Reader, route: string, times: Metric): f64 {
  const method = from.text();
  const requests = counter("rt_http_requests_total", "Requests whose answer has ended", [
    "route",
    "method",
    "status",
  ]);
  for (const status of CLASSES) {
    const count = from.number();
    if (count > 0) {
      const labels = new HashMap([["route", route], ["method", method], ["status", status]]);
      requests.of(labels).total = count;
    }
  }
  const bytes = from.number();
  const series = times.of(new HashMap([["route", route], ["method", method]]));
  series.total = from.number() / MICROSECONDS;
  series.count = 0;
  for (const at of series.inBucket.keys()) {
    const count = from.number();
    series.inBucket[at] = count;
    series.count += count;
  }
  return bytes;
}

function read(from: Reader): void {
  const buckets: f64[] = [];
  for (let left = from.number(); left > 0; left -= 1) {
    buckets.push(from.number() / MICROSECONDS);
  }
  readOpen(from);
  readAbuses(from);
  const times = declared({
    name: "rt_http_request_duration_seconds",
    help: "Time from the last byte of a request to the last one of its answer",
    kind: "histogram",
    labels: ["route", "method"],
    aggregate: "sum",
    buckets,
  });
  const sent = counter("rt_http_response_bytes_total", "Bytes of the bodies of the answers", [
    "route",
  ]);
  const bytes = new Map<string, f64>();
  for (let left = from.number(); left > 0; left -= 1) {
    const route = from.text();
    bytes.set(route, (bytes.get(route) ?? 0) + readRow(from, route, times));
  }
  for (const [route, count] of bytes) {
    sent.of(new HashMap([["route", route]])).total = count;
  }
}

let isServer = false;

/** Whether this core has had a connection, which a program without a server never has. */
function hasServed(call: Call): boolean {
  const limits = call.numberAt(0);
  isServer ||= AFTER_LIMITS.some((after) => call.numberAt(limits + after) > 0);
  return isServer;
}

/** Brings the metrics of the server up to date each time that they are exported. */
export function countRequests(): void {
  beforeExport(() => {
    const call = new Call(requestModule(), TRAFFIC).number(0);
    call.now();
    if (hasServed(call)) {
      read(new Reader(call));
    }
    call.end();
  });
}
