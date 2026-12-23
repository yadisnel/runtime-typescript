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

/** An object that says when another one is the same key. Two that are the same write the same parts. */
export interface Hashable {
  hash(h: Hasher): void;
  equals(other: this): boolean;
}

class KeyHasher implements Hasher {
  state = 0;

  writeI64(v: i64): void {
    this.join(integerHash(v));
  }

  writeF64(v: f64): void {
    this.join(keyHash<number>(v, hashOfOwn));
  }

  writeString(s: string): void {
    this.join(keyHash<string>(s, hashOfOwn));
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
    this.state = hashJoin(this.state, part);
  }
}

function hashOfOwn(part: Hashable): number {
  const hasher = new KeyHasher();
  part.hash(hasher);
  return hasher.state;
}

function isOwnSame(one: Hashable, other: Hashable): boolean {
  return one.equals(other);
}

/** The hash of a key: 31 bits, with the secret that each process picks. */
export function hashOf<K>(key: K): i64 {
  return wholeOf(keyHash<K>(key, hashOfOwn));
}

export function isEqual<K>(one: K, other: K): boolean {
  return isSameKey<K>(one, other, isOwnSame);
}
