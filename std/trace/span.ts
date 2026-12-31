// `Span` and the span of the running code (`contracts/api-observability.md`).

import type { HashMap } from "../collections/mod.ts";
import { TaskLocal } from "../core/task_local.ts";
import { type SpanContext, parentText, parsed, randomId } from "./context.ts";
import { timeNow } from "./native.ts";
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

let made: (context: SpanContext, parentId: string, name: string, kind: SpanKind) => Span;
let ended: (span: Span) => EndedSpan;
let named: (span: Span, name: string) => void;

/** The span of the running code. */
const spans = new TaskLocal<Span>();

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

/**
 * One of the operations of a trace, with its attributes and its events.
 * @example
 * ```ts
 * async function load(): Promise<string> {
 *   return await trace.span("load", async (span) => {
 *     span.addEvent("cache.miss");
 *     return "loaded";
 *   });
 * }
 * ```
 */
export class Span {
  readonly #context: SpanContext;
  readonly #parentId: string;
  #name: string;
  readonly #kind: SpanKind;
  readonly #start: i64 = timeNow();
  // Most spans have neither.
  #attributes: Map<string, AttributeValue> | undefined = undefined;
  #events: SpanEvent[] | undefined = undefined;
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
      attributes: span.#attributes ?? new Map(),
      events: span.#events ?? [],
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
      this.#attributes ??= new Map();
      this.#attributes.set(k, v);
    }
  }

  addEvent(name: string, attributes?: Attributes): void {
    if (this.#context.isSampled) {
      this.#happened({ name, time: timeNow(), attributes: copied(attributes) });
    }
  }

  #happened(event: SpanEvent): void {
    this.#events ??= [];
    this.#events.push(event);
  }

  recordError(e: Error): void {
    if (this.#context.isSampled) {
      const attributes = new Map<string, AttributeValue>([
        ["exception.type", e.name],
        ["exception.message", e.message],
        ["exception.stacktrace", e.stack ?? ""],
      ]);
      this.#happened({ name: "exception", time: timeNow(), attributes });
      this.#failure = e.message;
    }
  }
}

export function current(): Span | undefined {
  return spans.value;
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
  if (options?.attributes !== undefined) {
    for (const [k, v] of copied(options.attributes)) {
      span.setAttribute(k, v);
    }
  }
  return span;
}

/** Runs `f` in a new span, which ends when its promise is settled. */
export async function span<T>(
  name: string,
  f: (span: Span) => Promise<T>,
  options?: SpanOptions,
): Promise<T> {
  const own = started(name, options);
  return await spans.run(own, () => followed(own, f), options?.rest);
}

async function followed<T>(own: Span, f: (span: Span) => Promise<T>): Promise<T> {
  try {
    return await f(own);
  } catch (error) {
    own.recordError(error instanceof Error ? error : new Error(String(error)));
    throw error;
  } finally {
    exported(own);
  }
}

function exported(own: Span): void {
  if (own.context.isSampled) {
    tracing.export(ended(own));
  }
}

/** Begins a span of the code that runs, and of what goes on after each `await` of it, until it calls `end`. */
export function begun(name: string, options: SpanOptions): { own: Span; end: () => void } {
  const own = started(name, options);
  const close = spans.begin(own);
  const end = (): void => {
    exported(own);
    close(options.rest);
  };
  return { own, end };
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
