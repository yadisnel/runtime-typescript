// The method of a request in its span, with the names of OpenTelemetry for HTTP.

import type { AttributeValue } from "./span.ts";

/** Those of RFC 9110 and RFC 5789. Any other text may come from a client, and does not make the name of a span. */
const KNOWN: readonly string[] = [
  "GET",
  "HEAD",
  "POST",
  "PUT",
  "DELETE",
  "CONNECT",
  "OPTIONS",
  "TRACE",
  "PATCH",
];
const OTHER = "_OTHER";

/** What the name of the span says of a method. */
export function shownMethod(method: string): string {
  return KNOWN.includes(method) ? method : "HTTP";
}

export function methodAttributes(method: string): [string, AttributeValue][] {
  return KNOWN.includes(method)
    ? [["http.request.method", method]]
    : [["http.request.method", OTHER], ["http.request.method_original", method]];
}
