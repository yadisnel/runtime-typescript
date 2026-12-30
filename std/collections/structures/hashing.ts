import { hashJoin, integerHash, isSameKey, keyHash, retyped, wholeOf } from "../native.ts";

/** What takes the parts of a key that has its own hash. */
export interface Hasher {
  writeI64(v: i64): void;
  writeF64(v: f64): void;
  writeString(s: string): void;
  writeBytes(b: Uint8Array): void;
  /** The hash of what was written. */
  finish(): u64;
}

/**
 * An object that says when another one is the same key. Two that are the same write the same parts.
 * @example
 * ```ts
 * import { i64 } from "rt:num";
 * class Point implements Hashable {
 *   readonly x: i32;
 *   readonly y: i32;
 *
 *   constructor(x: i32, y: i32) {
 *     this.x = x;
 *     this.y = y;
 *   }
 *
 *   hash(h: Hasher): void {
 *     h.writeI64(i64(this.x));
 *     h.writeI64(i64(this.y));
 *   }
 *
 *   equals(other: Point): boolean {
 *     return this.x === other.x && this.y === other.y;
 *   }
 * }
 * const names = new HashMap([[new Point(1, 2), "a"]]);
 * console.log(names.get(new Point(1, 2))); // a
 * ```
 */
export interface Hashable {
  hash(h: Hasher): void;
  equals(other: this): boolean;
}

class KeyHasher implements Hasher {
  state = 0;

  constructor(private readonly secret: number) {}

  writeI64(v: i64): void {
    this.join(integerHash(v, this.secret));
  }

  writeF64(v: f64): void {
    this.join(keyHash<number>(v, hashOfOwn, this.secret));
  }

  writeString(s: string): void {
    this.join(keyHash<string>(s, hashOfOwn, this.secret));
  }

  writeBytes(b: Uint8Array): void {
    this.join(b.length);
    for (const byte of b) {
      this.join(byte);
    }
  }

  finish(): u64 {
    return retyped<i64, u64>(wholeOf(this.state));
  }

  private join(part: number): void {
    this.state = hashJoin(this.state, part, this.secret);
  }
}

function hashOfOwn(part: Hashable, secret: number): number {
  const hasher = new KeyHasher(secret);
  part.hash(hasher);
  return hasher.state;
}

function isOwnSame(one: Hashable, other: Hashable): boolean {
  return one.equals(other);
}

/** The hash of a key: 31 bits, with the secret of its table. */
export function hashOf<K>(key: K, secret: number): i64 {
  return wholeOf(keyHash<K>(key, hashOfOwn, secret));
}

export function isEqual<K>(one: K, other: K): boolean {
  return isSameKey<K>(one, other, isOwnSame);
}
