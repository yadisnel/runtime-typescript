// `ByteLengthQueuingStrategy` and `CountQueuingStrategy` (021 FR-005).
import type { View } from "../lang/array_buffer.ts";

export interface QueuingStrategyInit {
  highWaterMark: number;
}

function sizeInBytes(chunk: View): number {
  return chunk.byteLength;
}

function sizeOfOne(): number {
  return 1;
}

export class ByteLengthQueuingStrategy {
  readonly highWaterMark: number;
  readonly size: (chunk: View) => number = sizeInBytes;

  constructor(init: QueuingStrategyInit) {
    this.highWaterMark = init.highWaterMark;
  }
}

export class CountQueuingStrategy {
  readonly highWaterMark: number;
  readonly size: (chunk: unknown) => number = sizeOfOne;

  constructor(init: QueuingStrategyInit) {
    this.highWaterMark = init.highWaterMark;
  }
}
