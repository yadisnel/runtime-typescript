// `rt:trace`: the spans of what an application does, for OpenTelemetry.

import type { SpanContext } from "./context.ts";
import { current, extract, inject, type Span, span, type SpanOptions } from "./span.ts";

// An object with a generic function as the value of a property does not compile, and one of a class does.
class Trace {
  /** Runs `f` in a new span, which ends when its promise is settled. */
  span<T>(name: string, f: (span: Span) => Promise<T>, options?: SpanOptions): Promise<T> {
    return span(name, f, options);
  }

  /** The span of the running code. */
  current(): Span | undefined {
    return current();
  }

  /** Puts in `headers` those that say the current span to another system. */
  inject(headers: Headers): void {
    inject(headers);
  }

  /** The span that the headers of a request bring. */
  extract(headers: Headers): SpanContext | undefined {
    return extract(headers)?.shown;
  }
}

/**
 * Measures what the application does and sends it to OpenTelemetry.
 * @example
 * ```ts
 * const total = await trace.span("sum", async (span) => {
 *   span.setAttribute("parts", 2);
 *   return 1 + 2;
 * });
 * console.log(total); // 3
 * ```
 */
export const trace = new Trace();

export type { SpanContext } from "./context.ts";
export { Span } from "./span.ts";
export { configureTelemetry } from "./telemetry.ts";
