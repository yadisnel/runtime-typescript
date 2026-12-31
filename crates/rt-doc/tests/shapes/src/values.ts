// The values with functions of their own.

import { Kept } from "./inner/kept.ts";

/** What reads lengths. */
export const reader = class {
  /** The length that a text has. */
  static read(text: string): number {
    return Number(text);
  }
};

const MOST: number = 10;

/** A part of a number. */
export function part(value: number): number {
  return value / MOST;
}
/** The highest one. */
part.MOST = MOST;
part.of = (
  values: number[],
  at: number,
): number => values[at] ?? MOST;

class Ruler {
  constructor(private readonly most: number) {}

  /** Whether it can measure a length. */
  reaches(length: number): boolean {
    return length <= this.most;
  }
}

/** A ruler to measure with. */
export const ruler = new Ruler(MOST);

/** Half of a length. */
function half(length: number): number {
  return length / 2;
}

/** What makes lengths of others. */
export const lengths = {
  half,
  MOST,
  /** Twice a length. */
  double: (length: number): number => length * 2,
  third(length: number): number {
    return length / 3;
  },
};

/** A length, or nothing. */
export type Length = number | undefined;

/**
 * The functions of a length.
 * @example
 * ```ts
 * const length = Length.none();
 * ```
 */
export const Length = class {
  static none(): Length {
    return undefined;
  }
};

/** A list that has something. */
export class Listed extends Kept {
  private constructor(readonly first: string, private readonly rest: string[]) {
    super();
  }

  static of(first: string): Listed {
    return new Listed(first, []);
  }

  /** Gives each one. */
  *[Symbol.iterator](): Generator<string> {
    yield this.first;
    yield* this.rest;
  }
}
