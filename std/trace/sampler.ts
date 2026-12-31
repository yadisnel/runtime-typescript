// Which traces are kept.

import type { Identity } from "./context.ts";
import { badRatio } from "./errors.ts";

export type Sampler = { ratio: f64 } | "always" | "never" | "parent";

/** The bits at the end of the identifier of a trace that decide, and the numbers that they can be. */
const DECIDING: i64 = 0xff_ffff_ffff_ffff;
const NUMBERS = 2 ** 56;

export function check(sampler: Sampler): void {
  if (typeof sampler === "object" && !(sampler.ratio >= 0 && sampler.ratio <= 1)) {
    throw badRatio();
  }
}

/** Whether a new span is kept, by the end of the identifier of its trace. One with a parent does as its parent, so a trace is whole or is not there. */
export function isKept(sampler: Sampler, low: i64, parent?: Identity): boolean {
  if (sampler === "always" || sampler === "never") {
    return sampler === "always";
  }
  if (parent !== undefined) {
    return parent.isSampled;
  }
  return sampler === "parent" || Number(low & DECIDING) < sampler.ratio * NUMBERS;
}
