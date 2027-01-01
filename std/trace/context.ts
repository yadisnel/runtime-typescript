// The identity of a span and its form in the headers of a request: W3C Trace Context.

import { wrapped } from "../net/native.ts";

/** What tells a span from the others in every system of a trace. */
export interface SpanContext {
  /** 32 hexadecimal digits. */
  readonly traceId: string;
  /** 16 hexadecimal digits. */
  readonly spanId: string;
  readonly isSampled: boolean;
  /** What other systems keep in `tracestate`. */
  readonly state: string;
}

const TRACE_PARENT = /^([0-9a-f]{2})-([0-9a-f]{32})-([0-9a-f]{16})-([0-9a-f]{2})(-.*)?$/;
const NO_VERSION = "ff";
const FIRST_VERSION = "00";
const TRACE_ID = /^[0-9a-f]{32}$/;
const NOTHING = /^0+$/;
const SAMPLED = 1;
const HEX = 16;
/** The digits of a number of 32 bits, and how many of those numbers there are. */
const HALF = 8;
const RANDOM = 0x1_0000_0000;
const BYTE = 0xff;
/** The two digits of each byte. */
const BYTES: readonly string[] = Array.from(
  { length: BYTE + 1 },
  (_, byte) => byte.toString(HEX).padStart(2, "0"),
);

/** The 16 digits of a part of an identifier. */
function digitsOf(part: i64): string {
  let text = "";
  for (let shift: i64 = 56; shift >= 0; shift -= 8) {
    text += BYTES[Number((part >> shift) & 0xff)] ?? "";
  }
  return text;
}

/** The part of an identifier that 16 digits are. */
function partOf(digits: string): i64 {
  const high = Number.parseInt(digits.slice(0, HALF), HEX);
  const low = Number.parseInt(digits.slice(HALF), HEX);
  return (wrapped<number, i64>(high) << 32) | wrapped<number, i64>(low);
}

/** A part of a random identifier, never 0. */
function randomPart(): i64 {
  const high = wrapped<number, i64>(Math.random() * RANDOM);
  const low = wrapped<number, i64>(Math.random() * RANDOM);
  const part = (high << 32) | low;
  return part === 0 ? 1 : part;
}

/** The identity of a span of this program or of another. Its identifiers are numbers, since few spans need their texts. */
export class Identity {
  #shown: SpanContext | undefined = undefined;
  /** The two parts of the identifier of the trace. */
  readonly high: i64;
  readonly low: i64;
  readonly span: i64;
  readonly isSampled: boolean;
  readonly state: string;
  /** Whether it is of another system and nobody gets the spans of this program, which then have the same identity. */
  readonly isForwarded: boolean;

  constructor(
    high: i64,
    low: i64,
    span: i64,
    isSampled: boolean,
    state: string,
    isForwarded: boolean = false,
  ) {
    this.high = high;
    this.low = low;
    this.span = span;
    this.isSampled = isSampled;
    this.state = state;
    this.isForwarded = isForwarded;
  }

  /** What a program sees of it. */
  get shown(): SpanContext {
    this.#shown ??= {
      traceId: digitsOf(this.high) + digitsOf(this.low),
      spanId: digitsOf(this.span),
      isSampled: this.isSampled,
      state: this.state,
    };
    return this.#shown;
  }
}

/** The identity of `from`, for a program that tells others what it was told. */
export function forwarded({ high, low, span, isSampled, state }: Identity): Identity {
  return new Identity(high, low, span, isSampled, state, true);
}

/** The identity of a new span of the trace of `parent`. */
export function childOf(parent: Identity, isSampled: boolean): Identity {
  if (parent.isForwarded) {
    return parent;
  }
  return new Identity(parent.high, parent.low, randomPart(), isSampled, parent.state);
}

/** The identity of the first span of a trace, whose identifier is `traceId` when it is one. `isKept` is asked its end. */
export function firstOf(traceId: string | undefined, isKept: (low: i64) => boolean): Identity {
  const isGiven = traceId !== undefined && TRACE_ID.test(traceId);
  const high = isGiven ? partOf(traceId.slice(0, HEX)) : randomPart();
  const low = isGiven ? partOf(traceId.slice(HEX)) : randomPart();
  return new Identity(high, low, randomPart(), isKept(low), "");
}

/** What the text of `traceparent` says, or `undefined` when it is not one. */
export function parsed(parent: string | null, state: string | null): Identity | undefined {
  // Most requests come without it.
  if (parent === null) {
    return undefined;
  }
  const found = TRACE_PARENT.exec(parent.trim());
  const [, version = "", traceId = "", spanId = "", flags = "", more] = found ?? [];
  const isWrong =
    found === null ||
    version === NO_VERSION ||
    (version === FIRST_VERSION && more !== undefined) ||
    NOTHING.test(traceId) ||
    NOTHING.test(spanId);
  if (isWrong) {
    return undefined;
  }
  const isSampled = (Number.parseInt(flags, HEX) & SAMPLED) !== 0;
  const [high, low] = [partOf(traceId.slice(0, HEX)), partOf(traceId.slice(HEX))];
  return new Identity(high, low, partOf(spanId), isSampled, state ?? "");
}

/** The text of `traceparent` for a span. */
export function parentText(context: SpanContext): string {
  return `${FIRST_VERSION}-${context.traceId}-${context.spanId}-${context.isSampled ? "01" : "00"}`;
}
