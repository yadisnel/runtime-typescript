// The values that the contexts give to what is being written (042 FR-001). They are apart from the output, because what a
// variable of a module holds is on the heap (008): no variable reaches the page.

/** A value that a context gives to those inside it. */
export class Around {
  readonly key: object;
  readonly value: unknown;
  readonly outer: Around | null;
  readonly depth: i32;

  constructor(key: object, value: unknown, outer: Around | null) {
    this.key = key;
    this.value = value;
    this.outer = outer;
    this.depth = outer === null ? 1 : outer.depth + 1;
  }
}

/** The nearest value around what is being written. */
let current: Around | null = null;

export function around(): Around | null {
  return current;
}

/** How many values are around what is being written. */
export function depth(): i32 {
  return current === null ? 0 : current.depth;
}

/** The nearest one of `one` and those around it that has `most` values with it at most. */
export function outward(one: Around | null, most: i32): Around | null {
  let found = one;
  while (found !== null && found.depth > most) {
    found = found.outer;
  }
  return found;
}

/** The nearest value of `key`. */
export function nearest(key: object): Around | null {
  let one = current;
  while (one !== null && one.key !== key) {
    one = one.outer;
  }
  return one;
}

/** Runs `write` with the values of `inside` around it. */
export function within(inside: Around | null, write: () => void): void {
  const outer = current;
  current = inside;
  try {
    write();
  } finally {
    current = outer;
  }
}
