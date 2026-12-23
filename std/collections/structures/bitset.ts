import { elementAt, lengthOf, putAt } from "../native.ts";
import { bitsIn, zerosBelow } from "./bits.ts";
import { checkCount } from "./bounds.ts";

/** The bits of a word, and the shift and the mask that give the word and the bit of a position. */
const WORD_BITS: i64 = 64;
const WORD_SHIFT: i64 = 6;
const BIT_MASK: i64 = 63;
const LOWEST: i64 = 1;

/** A set of whole numbers from 0, a bit each. */
export class BitSet {
  private readonly words: i64[] = [];
  private bits: i64;

  constructor(size: i64 = 0) {
    checkCount(size);
    this.bits = size;
    this.fit();
  }

  /** The number of positions, set or not. */
  get size(): i64 {
    return this.bits;
  }

  get(i: i64): boolean {
    if (i < 0 || i >= this.bits) {
      return false;
    }
    return ((elementAt(this.words, i >> WORD_SHIFT) >> (i & BIT_MASK)) & LOWEST) !== 0;
  }

  set(i: i64, v = true): void {
    checkCount(i);
    if (i >= this.bits) {
      this.bits = i + 1;
      this.fit();
    }
    const at = i >> WORD_SHIFT;
    const bit = LOWEST << (i & BIT_MASK);
    const word = elementAt(this.words, at);
    putAt(this.words, v ? word | bit : word & ~bit, at);
  }

  /** Clears the bit `i`, or every bit without it. */
  clear(i?: i64): void {
    if (i === undefined) {
      for (let at: i64 = 0; at < lengthOf(this.words); at += 1) {
        putAt(this.words, 0, at);
      }
    } else if (this.get(i)) {
      this.set(i, false);
    }
  }

  flip(i: i64): void {
    this.set(i, !this.get(i));
  }

  /** The number of bits that are set. */
  count(): i64 {
    let total: i64 = 0;
    for (let at: i64 = 0; at < lengthOf(this.words); at += 1) {
      total += bitsIn(elementAt(this.words, at));
    }
    return total;
  }

  and(o: BitSet): BitSet {
    return this.joined(o, (one, other) => one & other);
  }

  or(o: BitSet): BitSet {
    return this.joined(o, (one, other) => one | other);
  }

  xor(o: BitSet): BitSet {
    return this.joined(o, (one, other) => one ^ other);
  }

  /** The positions of the bits that are set, in ascending order. */
  ones(): IteratorObject<i64> {
    return new Ones(this.words);
  }

  [Symbol.iterator](): Iterator<i64> {
    return this.ones();
  }

  /** A set of the larger of the two sizes whose words `join` gives. */
  private joined(o: BitSet, join: (one: i64, other: i64) => i64): BitSet {
    const out = new BitSet(this.bits > o.bits ? this.bits : o.bits);
    for (let at: i64 = 0; at < lengthOf(out.words); at += 1) {
      putAt(out.words, join(this.word(at), o.word(at)), at);
    }
    return out;
  }

  private word(at: i64): i64 {
    return at < lengthOf(this.words) ? elementAt(this.words, at) : 0;
  }

  /** Adds the words that `bits` positions need. */
  private fit(): void {
    while (lengthOf(this.words) * WORD_BITS < this.bits) {
      this.words.push(0);
    }
  }
}

/** The positions of the bits that are set in `words`. */
class Ones extends Iterator<i64> {
  private at: i64 = 0;
  private word: i64;

  constructor(private readonly words: readonly i64[]) {
    super();
    this.word = lengthOf(words) > 0 ? elementAt(words, 0) : 0;
  }

  next(): IteratorResult<i64> {
    while (this.word === 0) {
      this.at += 1;
      if (this.at >= lengthOf(this.words)) {
        this.at = lengthOf(this.words);
        return { done: true, value: undefined };
      }
      this.word = elementAt(this.words, this.at);
    }
    const bit = zerosBelow(this.word);
    this.word &= ~(LOWEST << bit);
    return { done: false, value: this.at * WORD_BITS + bit };
  }
}
