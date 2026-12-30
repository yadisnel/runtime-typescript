// Which traces are kept (053 FR-006).

import type { SpanContext } from "./context.ts";
import { badRatio } from "./errors.ts";

export type Sampler = { ratio: f64 } | "always" | "never" | "parent";

/** The digits at the end of the identifier of a trace that decide, and the numbers that they can be. */
const DECIDING = -14;
const NUMBERS = 2 ** 56;
const HEX = 16;

export function check(sampler: Sampler): void {
  if (typeof sampler === "object" && !(sampler.ratio >= 0 && sampler.ratio <= 1)) {
    throw badRatio();
  }
}

/** Whether a new span is kept. A span with a parent does as its parent, so a trace is whole or is not there. */
export function isKept(
  sampler: Sampler,
  traceId: string,
  parent: SpanContext | undefined,
): boolean {
  if (sampler === "always" || sampler === "never") {
    return sampler === "always";
  }
  if (parent !== undefined) {
    return parent.isSampled;
  }
  return sampler === "parent" ||
    Number.parseInt(traceId.slice(DECIDING), HEX) < sampler.ratio * NUMBERS;
}
