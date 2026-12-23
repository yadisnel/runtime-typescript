import { elementAt, firstPlaces, lengthOf, putAt } from "../native.ts";

/** Puts `value` at `place`, which may be the length, and moves what follows. */
export function insertAt<T>(items: T[], value: T, place: i64): void {
  items.push(value);
  for (let at = lengthOf(items) - 1; at > place; at -= 1) {
    putAt(items, elementAt(items, at - 1), at);
  }
  putAt(items, value, place);
}

/** Takes out the element at `place` and moves what follows. */
export function removeAt<T>(items: T[], place: i64): T {
  const value = elementAt(items, place);
  const last = lengthOf(items) - 1;
  for (let at = place; at < last; at += 1) {
    putAt(items, elementAt(items, at + 1), at);
  }
  firstPlaces(items, last);
  return value;
}

/** Takes the elements from `place` on out of `items`. */
export function takeFrom<T>(items: T[], place: i64): T[] {
  const out: T[] = [];
  for (let at = place; at < lengthOf(items); at += 1) {
    out.push(elementAt(items, at));
  }
  firstPlaces(items, place);
  return out;
}
