// The identity of a span and its form in the headers of a request: W3C Trace Context (053 FR-004).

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
const NOTHING = /^0+$/;
const SAMPLED = 1;
const HEX = 16;
/** The digits that one random number gives, and the numbers that they can be. */
const DIGITS = 8;
const RANDOM = 0x1_0000_0000;

/** A random identifier of some groups of eight digits, never all zeros. */
export function randomId(groups: number): string {
  let id = "";
  for (let group = 0; group < groups; group += 1) {
    id += Math.floor(Math.random() * RANDOM).toString(HEX).padStart(DIGITS, "0");
  }
  return NOTHING.test(id) ? randomId(groups) : id;
}

/** What the text of `traceparent` says, or `undefined` when it is not one. */
export function parsed(parent: string | null, state: string | null): SpanContext | undefined {
  const found = TRACE_PARENT.exec(parent?.trim() ?? "");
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
  return { traceId, spanId, isSampled, state: state ?? "" };
}

/** The text of `traceparent` for a span. */
export function parentText(context: SpanContext): string {
  return `${FIRST_VERSION}-${context.traceId}-${context.spanId}-${context.isSampled ? "01" : "00"}`;
}
