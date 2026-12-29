// The shapes and their areas. Each area is in square metres.

import type { Metres } from "./inner/units.ts";

export { metres } from "./inner/units.ts";
export { join } from "rt:path";

/**
 * A shape with four sides.
 *
 * Its sides are {@link Metres}.
 */
export interface Rectangle {
  /** How wide it is. */
  width: Metres;
  height: Metres;
}

/**
 * The area of a shape. It rounds nothing.
 *
 * A shape without a side has the area **zero**, and `<b>` is no tag.
 * @param shape - the shape to measure
 * @returns the area
 * @throws {RangeError} when a side is negative
 * @wrong tag
 * @example
 * ```ts
 * const size = area({ width: 2, height: 3 });
 * if (size !== 6) throw new Error(`it is ${size}`);
 * ```
 */
export function area(shape: Rectangle): number {
  if (shape.width < 0 || shape.height < 0) {
    throw new RangeError("a side is negative");
  }
  return shape.width * shape.height;
}

export const unit = 1;

/** A sum of areas. */
export class Total {
  #sum: number = 0;

  /** Adds an area. */
  add(size: number): void {
    this.#sum += size;
  }

  /** What there is so far. */
  get value(): number {
    return this.#sum;
  }
}

const hidden = 2;
