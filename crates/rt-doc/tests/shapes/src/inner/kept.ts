// What the lists share, which no program imports.

class Counted {
  /** How many there are. */
  get size(): number {
    return 1;
  }
}

export class Kept extends Counted {
  /** Takes everything out. */
  clear(): void {}
}
