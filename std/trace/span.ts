// `Span` and the span of the running code (`contracts/api-observability.md`).

import type { HashMap } from "../collections/mod.ts";
import { inside, TaskLocal } from "../core/task_local.ts";
import {
  childOf,
  firstOf,
  forwarded,
  Identity,
  type SpanContext,
  parentText,
  parsed,
} from "./context.ts";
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
  readonly context: Identity;
  /** The identifier of the parent, or 0. */
  readonly parentId: i64;
  readonly name: string;
  readonly kind: SpanKind;
  readonly start: i64;
  readonly end: i64;
  readonly attributes: ReadonlyMap<string, AttributeValue>;
  readonly events: readonly SpanEvent[];
  /**
   * The message of the error that ended the span: empty when only its attributes say it, and `undefined` when none did.
   */
  readonly failure: string | undefined;
}

// What the spans that have neither share.
const NO_ATTRIBUTES: ReadonlyMap<string, AttributeValue> = new Map();
const NO_EVENTS: readonly SpanEvent[] = [];

let made: (context: Identity, parentId: i64, name: string, kind: SpanKind) => Span;
let ended: (span: Span) => EndedSpan;
let identityOf: (span: Span) => Identity;
let named: (span: Span, name: string) => void;
let failed: (span: Span) => void;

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
  readonly #context: Identity;
  readonly #parentId: i64;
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
      attributes: span.#attributes ?? NO_ATTRIBUTES,
      events: span.#events ?? NO_EVENTS,
      failure: span.#failure,
    });
    identityOf = (span) => span.#context;
    named = (span, name) => {
      span.#name = name;
    };
    failed = (span) => {
      span.#failure ??= "";
    };
  }

  private constructor(context: Identity, parentId: i64, name: string, kind: SpanKind) {
    this.#context = context;
    this.#parentId = parentId;
    this.#name = name;
    this.#kind = kind;
  }

  get context(): SpanContext {
    return this.#context.shown;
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

function identityNow(): Identity | undefined {
  const own = spans.value;
  return own === undefined ? undefined : identityOf(own);
}

/** Gives a span that has not ended another name. */
export function rename(span: Span, name: string): void {
  named(span, name);
}

/** Marks a span as failed without an error: its attributes say why. */
export function fail(span: Span): void {
  failed(span);
}

/** The options of `trace.span`, and what a request brings, for the modules of the library. */
export interface SpanOptions {
  kind?: SpanKind;
  attributes?: Attributes;
  parent?: Identity;
  /** The id of the trace of a span without a parent. */
  traceId?: string;
  /** The code of the span that goes on when it has ended, which stays in its trace. */
  rest?: () => Promise<void>;
}

function started(name: string, options: SpanOptions | undefined): Span {
  const { sampler } = tracing;
  const parent = options?.parent ?? identityNow();
  const context = parent === undefined
    ? firstOf(options?.traceId, (low) => isKept(sampler, low))
    : childOf(parent, isKept(sampler, parent.low, parent));
  const span = made(context, parent?.span ?? 0, name, options?.kind ?? "internal");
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
  const call = spans.open(own);
  try {
    return await inside(call.number, () => f(own));
  } catch (error) {
    own.recordError(error instanceof Error ? error : new Error(String(error)));
    throw error;
  } finally {
    exported(own);
    spans.close(call, options?.rest);
  }
}

function exported(own: Span): void {
  if (identityOf(own).isSampled) {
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

/**
 * Makes `parent`, of another system, the span of the code that runs, and of what goes on after each `await` of it, until it
 * calls what this returns. What the code asks of others has the same `traceparent`.
 */
export function passedOn(parent: Identity, rest: () => Promise<void>): () => void {
  const close = spans.begin(made(forwarded(parent), 0, "", "internal"));
  return () => {
    close(rest);
  };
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

export function extract(headers: Headers): Identity | undefined {
  return parsed(headers.get("traceparent"), headers.get("tracestate"));
}
