// The spans that the clients of the library make.

import { HashMap } from "../collections/mod.ts";
import { type AttributeValue, current, span, type SpanKind } from "./span.ts";

/** What tells an error from others: its code, or its name when it has none. */
function typeOf(error: unknown): string {
  return error instanceof Error ? error.code ?? error.name : typeof error;
}

/** Runs `f` in a span that is a child of the current one. Without one there is no trace, and `f` runs alone. */
export async function inChild<T>(
  name: string,
  kind: SpanKind,
  attributes: [string, AttributeValue][],
  f: () => Promise<T>,
): Promise<T> {
  if (current() === undefined) {
    return await f();
  }
  return await span(
    name,
    async (own) => {
      try {
        return await f();
      } catch (error) {
        own.setAttribute("error.type", typeOf(error));
        throw error;
      }
    },
    { kind, attributes: new HashMap(attributes) },
  );
}
