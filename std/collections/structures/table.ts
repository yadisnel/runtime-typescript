import {
  elementAt,
  firstPlaces,
  hashSecret,
  keyOf,
  lengthOf,
  listWith,
  putAt,
  retyped,
} from "../native.ts";
import { checkUnchanged } from "./bounds.ts";
import { hashOf, isEqual } from "./hashing.ts";

// A Swiss table. Each slot has a control byte: seven bits of the hash of its key, or a mark. A word has the bytes of a
// group of eight slots, so one operation compares them all; it has no sign, and no sum here goes past it. The keys are
// apart, one after another in a list, and a slot has the place of its key there.

const GROUP: i64 = 8;
const TAG_BITS: i64 = 7;
const TAG: i64 = 0x7f;
const HALF: u64 = 32;
/** A word with 1, with 0x7f and with 0x80 in each byte. */
const ONES: u64 = ((0x01010101 satisfies u64) << HALF) | 0x01010101;
const LOWS: u64 = ONES * 0x7f;
const HIGHS: u64 = ONES << 7;
/** The control byte of a slot that never had a key, and that of one whose key was removed. */
const EMPTY: u64 = 0x80;
const REMOVED: u64 = 0xff;
const BYTE: u64 = 0xff;
/** A table is full when seven of each eight slots have been used. */
const USED_IN_GROUP: i64 = 7;

/** The highest bit of each byte of `word` that is 0. */
function zeroBytes(word: u64): u64 {
  return ~(((word & LOWS) + LOWS) | word | LOWS);
}

/** The highest bit of the byte of each slot that never had a key. */
function emptyBytes(word: u64): u64 {
  return word & ~(word << 1) & HIGHS;
}

/** The first slot of a group whose byte has its highest bit in `found`, which has one. */
function firstSlot(found: u64): u64 {
  let rest = found;
  let slot: u64 = 0;
  if ((rest & 0xffffffff) === 0) {
    rest >>= 32;
    slot = 4;
  }
  if ((rest & 0xffff) === 0) {
    rest >>= 16;
    slot += 2;
  }
  return (rest & 0xff) === 0 ? slot + 1 : slot;
}

/** The keys of a map or the values of a set, each one with a place from 0 on. */
// The collections extend it, and do not have one: the code of a method knows the class of `this`, while a call of a
// method of another object looks at which of the classes of the program it is of.
export abstract class Table<K> {
  protected readonly items: K[] = [];
  private readonly hashes: i64[] = [];
  /** A word for each group of slots, whose number is a power of two or 0. */
  private controls: u64[] = [];
  /** The place of the key of each slot. */
  private places: i64[] = [];
  /** How many slots that never had a key can still get one. */
  private free: i64 = 0;
  /** What the hashes are made with. */
  private secret = hashSecret();

  get size(): i64 {
    return lengthOf(this.items);
  }

  // What a `for…of` goes over the keys with, from the last one (`contracts/cursors.md`).
  protected first$(): i64 {
    return this.size - 1;
  }

  protected after$(at: i64): i64 {
    return (at < this.size ? at : this.size) - 1;
  }

  /** The hash of a key to look for. */
  protected hashOf(key: K): i64 {
    return hashOf(key, this.secret);
  }

  /** The hash of a key that the table may get: from now on it has the secret of the process, not that of a build. */
  protected hashOfNew(key: K): i64 {
    if (this.secret !== 0 && hashSecret() === 0) {
      const size = this.size;
      const hashes: i64[] = listWith(size);
      for (let place: i64 = 0; place < size; place += 1) {
        hashes.push(hashOf(elementAt(this.items, place), 0));
        checkUnchanged(this.size === size);
      }
      for (let place: i64 = 0; place < size; place += 1) {
        putAt(this.hashes, elementAt(hashes, place), place);
      }
      this.secret = 0;
      this.rebuild(size);
    }
    return this.hashOf(key);
  }

  /** The place of `key`, whose hash is `hash`, or -1. */
  protected search(key: K, hash: i64): i64 {
    const controls = this.controls;
    const places = this.places;
    const size = this.size;
    const last = lengthOf(controls) - 1;
    if (last < 0) {
      return -1;
    }
    const tags = retyped<i64, u64>(hash & TAG) * ONES;
    let group = (hash >> TAG_BITS) & last;
    for (let step: i64 = 1;; step += 1) {
      const word = elementAt(controls, group);
      for (let found = zeroBytes(word ^ tags); found !== 0; found &= found - 1) {
        const place = elementAt(places, group * GROUP + retyped<u64, i64>(firstSlot(found)));
        if (elementAt(this.hashes, place) === hash) {
          const isFound = isEqual(elementAt(this.items, place), key);
          // The `equals` of a key is a function of the program.
          checkUnchanged(this.size === size && this.controls === controls);
          if (isFound) {
            return place;
          }
        }
      }
      if (emptyBytes(word) !== 0) {
        return -1;
      }
      // Growing steps go through every group, because their number is a power of two.
      group = (group + step) & last;
    }
  }

  /** Adds `key`, which the table does not have, in the place after the last one. */
  protected append(key: K, hash: i64): void {
    if (this.free === 0) {
      this.rebuild(this.size + 1);
    }
    this.enter(hash, this.size);
    this.items.push(keyOf(key));
    this.hashes.push(hash);
  }

  /** Takes out the key at `place`, which the last key takes. */
  protected takeOut(place: i64): void {
    this.leave(this.slotOf(place));
    const last = this.size - 1;
    if (place !== last) {
      putAt(this.places, place, this.slotOf(last));
      putAt(this.items, elementAt(this.items, last), place);
      putAt(this.hashes, elementAt(this.hashes, last), place);
    }
    firstPlaces(this.items, last);
    firstPlaces(this.hashes, last);
  }

  protected takeOutAll(): void {
    firstPlaces(this.items, 0);
    firstPlaces(this.hashes, 0);
    this.controls = [];
    this.places = [];
    this.free = 0;
  }

  /** Makes room for `count` more keys. */
  protected makeRoom(count: i64): void {
    if (count > this.free) {
      this.rebuild(this.size + count);
    }
  }

  /** Makes the slots again, for `count` keys and as many again before the next time. */
  private rebuild(count: i64): void {
    let groups: i64 = 1;
    while (groups * USED_IN_GROUP < count) {
      groups *= 2;
    }
    if (groups * USED_IN_GROUP < 2 * this.size) {
      groups *= 2;
    }
    const controls: u64[] = listWith(groups);
    const places: i64[] = listWith(groups * GROUP);
    for (let group: i64 = 0; group < groups; group += 1) {
      controls.push(HIGHS);
      for (let slot: i64 = 0; slot < GROUP; slot += 1) {
        places.push(0);
      }
    }
    this.controls = controls;
    this.places = places;
    this.free = groups * USED_IN_GROUP;
    for (let place: i64 = 0; place < this.size; place += 1) {
      this.enter(elementAt(this.hashes, place), place);
    }
  }

  /** Gives a slot to the key at `place`. */
  private enter(hash: i64, place: i64): void {
    const last = lengthOf(this.controls) - 1;
    let group = (hash >> TAG_BITS) & last;
    let step: i64 = 1;
    while ((elementAt(this.controls, group) & HIGHS) === 0) {
      group = (group + step) & last;
      step += 1;
    }
    const word = elementAt(this.controls, group);
    const slot = firstSlot(word & HIGHS);
    if (((word >> (slot * 8)) & BYTE) === EMPTY) {
      this.free -= 1;
    }
    this.mark(group, slot, retyped<i64, u64>(hash & TAG));
    putAt(this.places, place, group * GROUP + retyped<u64, i64>(slot));
  }

  /** The slot of the key at `place`. */
  private slotOf(place: i64): i64 {
    const last = lengthOf(this.controls) - 1;
    const hash = elementAt(this.hashes, place);
    const tags = retyped<i64, u64>(hash & TAG) * ONES;
    let group = (hash >> TAG_BITS) & last;
    for (let step: i64 = 1;; step += 1) {
      for (
        let found = zeroBytes(elementAt(this.controls, group) ^ tags);
        found !== 0;
        found &= found - 1
      ) {
        const slot = group * GROUP + retyped<u64, i64>(firstSlot(found));
        if (elementAt(this.places, slot) === place) {
          return slot;
        }
      }
      group = (group + step) & last;
    }
  }

  /** Marks `slot` as one without a key. A search ends at a group with a slot that never had one. */
  private leave(slot: i64): void {
    const group = slot >> 3;
    const inGroup = retyped<i64, u64>(slot & (GROUP - 1));
    const isEnd = emptyBytes(elementAt(this.controls, group)) !== 0;
    this.mark(group, inGroup, isEnd ? EMPTY : REMOVED);
    if (isEnd) {
      this.free += 1;
    }
  }

  private mark(group: i64, slot: u64, control: u64): void {
    const shift = slot * 8;
    putAt(
      this.controls,
      (elementAt(this.controls, group) & ~(BYTE << shift)) | (control << shift),
      group,
    );
  }
}

/** What `read` gives for each place below `size()`, from the last one. The walk may remove what it is at. */
export class FromLast<T> extends Iterator<T> {
  private at: i64;

  constructor(private readonly size: () => i64, private readonly read: (place: i64) => T) {
    super();
    this.at = size();
  }

  next(): IteratorResult<T> {
    const size = this.size();
    this.at = (this.at < size ? this.at : size) - 1;
    if (this.at < 0) {
      this.at = 0;
      return { value: undefined, done: true };
    }
    return { value: this.read(this.at), done: false };
  }
}
