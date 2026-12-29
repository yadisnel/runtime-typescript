// The spans that the clients of the library make (053 FR-008).

import { HashMap } from "../collections/mod.ts";
import { type AttributeValue, current, span, type SpanKind } from "./span.ts";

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
  return await span(name, async () => await f(), { kind, attributes: new HashMap(attributes) });
}
