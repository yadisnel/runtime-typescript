// The calls of `rt:trace` to `crates/rt-std-telemetry`, whose `calls.rs` has the same numbers and says what each one takes.

import { Call } from "../lang/calls.ts";
import { wrapped } from "../net/native.ts";
import { fitting } from "../time/native.ts";
import type { Failure } from "../web/insights.ts";
import { badTelemetry } from "./errors.ts";
import { telemetryModule, timeNow } from "./native.ts";
import type { AttributeValue, EndedSpan, SpanKind } from "./span.ts";

const CONFIGURE: i64 = 0;
const EXPORT: i64 = 1;
const DROPPED: i64 = 2;
const CONFIGURE_REPORTS: i64 = 3;
const REPORT: i64 = 4;

/** The kinds of the values of the attributes. */
const TEXT: i64 = 0;
const INTEGER: i64 = 1;
const BOOLEAN: i64 = 2;
const FLOAT: i64 = 3;

/** The numbers of the kinds of spans in OTLP. */
const KINDS: Readonly<Record<SpanKind, i64>> = {
  internal: 1,
  server: 2,
  client: 3,
  producer: 4,
  consumer: 5,
};

/** How a body is written; `sentry` is for the reports alone. */
export type Encoding = "protobuf" | "json" | "sentry";

const ENCODINGS: Readonly<Record<Encoding, i64>> = { protobuf: 0, json: 1, sentry: 2 };

/** Where the spans or the reports go, and how. */
interface Destination {
  readonly url: URL;
  readonly encoding: Encoding;
  /** Nanoseconds. */
  readonly interval: i64;
  readonly headers: ReadonlyMap<string, string>;
  readonly resource: ReadonlyMap<string, string>;
}

function putValue(call: Call, value: AttributeValue): void {
  if (typeof value === "string") {
    call.number(TEXT).text(value);
  } else if (typeof value === "boolean") {
    call.number(BOOLEAN).flag(value);
  } else {
    putNumber(call, value);
  }
}

/** A number without a fraction that 64 bits hold is an integer. */
function putNumber(call: Call, value: i64 | f64): void {
  const whole = fitting<i64 | f64, i64>(value);
  if (whole !== null && Number(whole) === Number(value)) {
    call.number(INTEGER).number(whole);
  } else {
    call.number(FLOAT).text(`${value}`);
  }
}

function putAttributes(call: Call, attributes: ReadonlyMap<string, AttributeValue>): void {
  call.number(wrapped<number, i64>(attributes.size));
  for (const [key, value] of attributes) {
    call.text(key);
    putValue(call, value);
  }
}

function configured(operation: i64, to: Destination): void {
  const { url, headers, resource } = to;
  const isTls = url.protocol === "https:";
  const port = url.port === "" ? (isTls ? 443 : 80) : Number.parseInt(url.port, 10);
  const call = new Call(telemetryModule(), operation)
    .flag(isTls)
    .number(wrapped<number, i64>(port))
    .number(ENCODINGS[to.encoding])
    .number(to.interval)
    .text(url.hostname)
    .text(`${url.pathname}${url.search}`)
    .number(wrapped<number, i64>(headers.size));
  for (const [name, value] of headers) {
    call.text(name).text(value);
  }
  putAttributes(call, new Map<string, AttributeValue>(resource));
  call.now();
  const problem = call.hasFailed ? call.textAt(0) : "";
  call.end();
  if (problem !== "") {
    throw badTelemetry("The exporter", `able to start: ${problem}`);
  }
}

export function configure(to: Destination): void {
  configured(CONFIGURE, to);
}

export function configureReports(to: Destination): void {
  configured(CONFIGURE_REPORTS, to);
}

/** Leaves an error for the thread that sends them. */
export function report({ error, request, kind, island = "", ip }: Failure): void {
  const call = new Call(telemetryModule(), REPORT)
    .number(timeNow())
    .text(error.stack ?? "")
    .text(kind)
    .text(island)
    .text(request.method)
    .text(request.path)
    .text(request.route)
    .text(request.traceId)
    .text(ip);
  call.now();
  call.end();
}

export function send(span: EndedSpan): void {
  const { context, failure } = span;
  const call = new Call(telemetryModule(), EXPORT)
    .number(KINDS[span.kind])
    .number(span.start)
    .number(span.end)
    .flag(failure !== undefined)
    .number(context.high)
    .number(context.low)
    .number(context.span)
    .number(span.parentId)
    .text(context.state)
    .text(span.name)
    .text(failure ?? "");
  putAttributes(call, span.attributes);
  call.number(wrapped<number, i64>(span.events.length));
  for (const { time, name, attributes } of span.events) {
    call.number(time).text(name);
    putAttributes(call, attributes);
  }
  call.now();
  call.end();
}

/** How many spans of the program never got to a collector, and how many reports. */
export function dropped(): { spans: i64; reports: i64 } {
  const call = new Call(telemetryModule(), DROPPED);
  call.now();
  const lost = { spans: call.numberAt(0), reports: call.numberAt(1) };
  call.end();
  return lost;
}
