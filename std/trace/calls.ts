// The calls of `rt:trace` to `crates/rt-std-telemetry`, whose `calls.rs` has the same numbers and says what each one takes.

import { Call } from "../lang/calls.ts";
import { wrapped } from "../net/native.ts";
import { fitting } from "../time/native.ts";
import { badTelemetry } from "./errors.ts";
import { telemetryModule } from "./native.ts";
import type { AttributeValue, EndedSpan, SpanKind } from "./span.ts";

const CONFIGURE: i64 = 0;
const EXPORT: i64 = 1;
const DROPPED: i64 = 2;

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

/** Where the spans go, and how. */
interface Destination {
  readonly url: URL;
  readonly isJson: boolean;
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

export function configure(to: Destination): void {
  const { url, headers, resource } = to;
  const isTls = url.protocol === "https:";
  const port = url.port === "" ? (isTls ? 443 : 80) : Number.parseInt(url.port, 10);
  const call = new Call(telemetryModule(), CONFIGURE)
    .flag(isTls)
    .number(wrapped<number, i64>(port))
    .flag(to.isJson)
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
    throw badTelemetry("The exporter of the traces", `able to start: ${problem}`);
  }
}

export function send(span: EndedSpan): void {
  const { context, failure } = span;
  const call = new Call(telemetryModule(), EXPORT)
    .number(KINDS[span.kind])
    .number(span.start)
    .number(span.end)
    .flag(failure !== undefined)
    .text(context.traceId)
    .text(context.spanId)
    .text(span.parentId)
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

/** How many spans of the program never got to a collector. */
export function dropped(): i64 {
  const call = new Call(telemetryModule(), DROPPED);
  call.now();
  const count = call.numberAt(0);
  call.end();
  return count;
}
