// `ByteLengthQueuingStrategy` and `CountQueuingStrategy`.
import type { View } from "../lang/array_buffer.ts";

/** How much a stream keeps before it asks for no more. */
export interface QueuingStrategyInit {
  highWaterMark: number;
}

// Both have the name `size` in the standard.
const sizeInBytes = function size(chunk: View): number {
  return chunk.byteLength;
};

const sizeOfOne = function size(): number {
  return 1;
};

/**
 * How much a stream keeps waiting, counted in bytes.
 * @example
 * ```ts
 * const strategy = new ByteLengthQueuingStrategy({ highWaterMark: 1024 });
 * console.log(strategy.size(new Uint8Array(10))); // 10
 * ```
 */
export class ByteLengthQueuingStrategy {
  readonly highWaterMark: number;
  readonly size: (chunk: View) => number = sizeInBytes;

  constructor(init: QueuingStrategyInit) {
    this.highWaterMark = init.highWaterMark;
  }

  get [Symbol.toStringTag](): string {
    return "ByteLengthQueuingStrategy";
  }
}

/**
 * How much a stream keeps waiting, counted in parts.
 * @example
 * ```ts
 * const strategy = new CountQueuingStrategy({ highWaterMark: 4 });
 * console.log(strategy.size("anything")); // 1
 * ```
 */
export class CountQueuingStrategy {
  readonly highWaterMark: number;
  readonly size: (chunk: unknown) => number = sizeOfOne;

  constructor(init: QueuingStrategyInit) {
    this.highWaterMark = init.highWaterMark;
  }

  get [Symbol.toStringTag](): string {
    return "CountQueuingStrategy";
  }
}
