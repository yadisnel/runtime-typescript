// What is inside an answer of JSON.

import { type JsonValue, pointed } from "../json/value.ts";

/** The text at `path` of an answer; empty when there is none. */
export function textAt(value: JsonValue, path: string): string {
  const found = pointed(value, path);
  return typeof found === "string" ? found : "";
}

export function numberAt(value: JsonValue, path: string): number {
  const found = pointed(value, path);
  return typeof found === "number" ? found : 0;
}

export function listAt(value: JsonValue, path: string): JsonValue[] {
  const found = pointed(value, path);
  return Array.isArray(found) ? found : [];
}
