// The bytes that the results of all the cached functions of a core share (066 FR-002).

import { evictions } from "./figures.ts";

/** A result that takes some of them. */
export interface Kept {
  readonly bytes: i64;
  /** Takes the result out of its function. */
  drop(): void;
}

export class Room {
  readonly #most: i64;
  /** The results, the one that was read the longest ago first. */
  readonly #kept = new Set<Kept>();
  #bytes: i64 = 0;

  constructor(most: i64) {
    this.#most = most;
  }

  /** Makes room for a result, unless it does not fit even alone. */
  add(one: Kept): boolean {
    if (one.bytes > this.#most) {
      return false;
    }
    for (const oldest of this.#kept) {
      if (this.#bytes <= this.#most - one.bytes) {
        break;
      }
      evictions.inc();
      this.remove(oldest);
      oldest.drop();
    }
    this.#kept.add(one);
    this.#bytes += one.bytes;
    return true;
  }

  /** Notes that a result was read. */
  touch(one: Kept): void {
    if (this.#kept.delete(one)) {
      this.#kept.add(one);
    }
  }

  remove(one: Kept): void {
    if (this.#kept.delete(one)) {
      this.#bytes -= one.bytes;
    }
  }
}
