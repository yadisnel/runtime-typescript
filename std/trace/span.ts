// `Span` and the span of the running code (053 `contracts/api-observability.md`). The code that a span runs, and what
// goes on after each `await` of it, has the number of the span.

import type { HashMap } from "../collections/mod.ts";
import { detached } from "../lang/native.ts";
import { type SpanContext, parentText, parsed, randomId } from "./context.ts";
import { taskContext, taskContextSet, timeNow } from "./native.ts";
import { type Sampler, isKept } from "./sampler.ts";

export type AttributeValue = string | i64 | f64 | boolean;
type Attributes = HashMap<string, AttributeValue>;
export type SpanKind = "internal" | "server" | "client" | "producer" | "consumer";

interface SpanEvent {
  readonly name: string;
  readonly time: i64;
  readonly attributes: ReadonlyMap<string, AttributeValue>;
}

/** A span that ended, as the exporter takes it. */
export interface EndedSpan {
  readonly context: SpanContext;
  /** The identifier of the parent, or an empty text. */
  readonly parentId: string;
  readonly name: string;
  readonly kind: SpanKind;
  readonly start: i64;
  readonly end: i64;
  readonly attributes: ReadonlyMap<string, AttributeValue>;
  readonly events: readonly SpanEvent[];
  /** The message of the error that ended the span, or `undefined` when none did. */
  readonly failure: string | undefined;
}

/** The groups of digits of the identifier of a trace and of that of a span. */
const TRACE_GROUPS = 4;
const SPAN_GROUPS = 2;
/** The number of the code of no span. */
const NONE: i64 = 0;

let made: (context: SpanContext, parentId: string, name: string, kind: SpanKind) => Span;
let ended: (span: Span) => EndedSpan;
let named: (span: Span, name: string) => void;

/** The spans that have not ended, by the number that their code has. */
const open = new Map<i64, Span>();
let last: i64 = NONE;

/** What a program sets of its traces, and where the spans go. */
export const tracing = {
  sampler: "parent" as Sampler,
  /** Whether somebody gets the spans. */
  isExported: false,
  export: (_span: EndedSpan): void => {},
};

function copied(attributes: Attributes | undefined): Map<string, AttributeValue> {
  return attributes === undefined ? new Map() : attributes.toMap();
}

export class Span {
  readonly #context: SpanContext;
  readonly #parentId: string;
  #name: string;
  readonly #kind: SpanKind;
  readonly #start: i64 = timeNow();
  readonly #attributes = new Map<string, AttributeValue>();
  readonly #events: SpanEvent[] = [];
  #failure: string | undefined = undefined;

  static {
    made = (context, parentId, name, kind) => new Span(context, parentId, name, kind);
    ended = (span) => ({
      context: span.#context,
      parentId: span.#parentId,
      name: span.#name,
      kind: span.#kind,
      start: span.#start,
      end: timeNow(),
      attributes: span.#attributes,
      events: span.#events,
      failure: span.#failure,
    });
    named = (span, name) => {
      span.#name = name;
    };
  }

  private constructor(context: SpanContext, parentId: string, name: string, kind: SpanKind) {
    this.#context = context;
    this.#parentId = parentId;
    this.#name = name;
    this.#kind = kind;
  }

  get context(): SpanContext {
    return this.#context;
  }

  setAttribute(k: string, v: AttributeValue): void {
    if (this.#context.isSampled) {
      this.#attributes.set(k, v);
    }
  }

  addEvent(name: string, attributes?: Attributes): void {
    if (this.#context.isSampled) {
      this.#events.push({ name, time: timeNow(), attributes: copied(attributes) });
    }
  }

  recordError(e: Error): void {
    if (this.#context.isSampled) {
      const attributes = new Map<string, AttributeValue>([
        ["exception.type", e.name],
        ["exception.message", e.message],
        ["exception.stacktrace", e.stack ?? ""],
      ]);
      this.#events.push({ name: "exception", time: timeNow(), attributes });
      this.#failure = e.message;
    }
  }
}

export function current(): Span | undefined {
  return open.get(taskContext());
}

/** Gives a span that has not ended another name. */
export function rename(span: Span, name: string): void {
  named(span, name);
}

/** The options of `trace.span`, and what a request brings, for the modules of the library. */
export interface SpanOptions {
  kind?: SpanKind;
  attributes?: Attributes;
  parent?: SpanContext;
  /** The id of the trace of a span without a parent. */
  traceId?: string;
  /** The code of the span that goes on when it has ended, which stays in its trace. */
  rest?: () => Promise<void>;
}

function started(name: string, options: SpanOptions | undefined): Span {
  const parent = options?.parent ?? current()?.context;
  const traceId = parent?.traceId ?? options?.traceId ?? randomId(TRACE_GROUPS);
  const isSampled = isKept(tracing.sampler, traceId, parent);
  const context = { traceId, spanId: randomId(SPAN_GROUPS), isSampled, state: parent?.state ?? "" };
  const span = made(context, parent?.spanId ?? "", name, options?.kind ?? "internal");
  for (const [k, v] of copied(options?.attributes)) {
    span.setAttribute(k, v);
  }
  return span;
}

/** Puts a new span among those that have not ended, and gives its number. */
function opened(own: Span): i64 {
  last += 1;
  open.set(last, own);
  return last;
}

/** Ends the span with a number. */
function closed(id: i64, own: Span, rest: (() => Promise<void>) | undefined): void {
  if (own.context.isSampled) {
    tracing.export(ended(own));
  }
  if (rest === undefined) {
    open.delete(id);
  } else {
    detached(forget(id, rest));
  }
}

/** Runs `f` in a new span, which ends when its promise is settled. */
export async function span<T>(
  name: string,
  f: (span: Span) => Promise<T>,
  options?: SpanOptions,
): Promise<T> {
  const own = started(name, options);
  const id = opened(own);
  try {
    return await inside(id, own, f);
  } catch (error) {
    own.recordError(error instanceof Error ? error : new Error(String(error)));
    throw error;
  } finally {
    closed(id, own, options?.rest);
  }
}

/** Begins a span of the code that runs, and of what goes on after each `await` of it, until it calls `end`. */
export function begun(name: string, options: SpanOptions): { own: Span; end: () => void } {
  const own = started(name, options);
  const id = opened(own);
  const before = taskContextSet(id);
  const end = (): void => {
    taskContextSet(before);
    closed(id, own, options.rest);
  };
  return { own, end };
}

async function forget(id: i64, rest: () => Promise<void>): Promise<void> {
  await rest();
  open.delete(id);
}

/** Calls `f` with the number of its span; the code that comes after the call has the one it had. */
function inside<T>(id: i64, own: Span, f: (span: Span) => Promise<T>): Promise<T> {
  const before = taskContextSet(id);
  try {
    return f(own);
  } finally {
    taskContextSet(before);
  }
}

/** The headers that say the current span to another system; none without a span. */
export function carried(): [string, string][] {
  const context = current()?.context;
  if (context === undefined) {
    return [];
  }
  const parent: [string, string] = ["traceparent", parentText(context)];
  return context.state === "" ? [parent] : [parent, ["tracestate", context.state]];
}

export function inject(headers: Headers): void {
  for (const [name, value] of carried()) {
    headers.set(name, value);
  }
}

export function extract(headers: Headers): SpanContext | undefined {
  return parsed(headers.get("traceparent"), headers.get("tracestate"));
}
