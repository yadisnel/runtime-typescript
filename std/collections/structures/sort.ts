import { elementAt, lengthOf, listWith, putAt } from "../native.ts";

type Compare<T> = (a: T, b: T) => i32;

/** The longest run that insertion sorts, which is faster than the rest for a few elements. */
const SHORT: i64 = 20;
/** From this length on the pivot is the middle one of nine elements and not of three. */
const LONG: i64 = 128;
/** The moves after which a run is not taken for one that is almost in order. */
const FEW_MOVES: i64 = 8;

function swap<T>(items: T[], one: i64, other: i64): void {
  const value = elementAt(items, one);
  putAt(items, elementAt(items, other), one);
  putAt(items, value, other);
}

/**
 * Sorts the elements from `low` up to `high` by insertion. Equal elements keep their order. It stops after `most` moves,
 * and then gives false.
 */
function insertionSort<T>(
  items: T[],
  [low, high]: readonly [i64, i64],
  most: i64,
  compare: Compare<T>,
): boolean {
  let moves: i64 = 0;
  for (let at = low + 1; at < high; at += 1) {
    const value = elementAt(items, at);
    let to = at;
    while (to > low && compare(value, elementAt(items, to - 1)) < 0) {
      putAt(items, elementAt(items, to - 1), to);
      to -= 1;
    }
    putAt(items, value, to);
    moves += at - to;
    if (moves > most) {
      return false;
    }
  }
  return true;
}

/** Merges the sorted runs from `low` to `middle` and from there to `high` of `from` into `to`. */
function merge<T>(
  from: readonly T[],
  to: T[],
  runs: readonly [i64, i64, i64],
  compare: Compare<T>,
): void {
  const [low, middle, high] = runs;
  let left = low;
  let right = middle;
  for (let at = low; at < high; at += 1) {
    const takesLeft =
      left < middle &&
      (right >= high || compare(elementAt(from, right), elementAt(from, left)) >= 0);
    if (takesLeft) {
      putAt(to, elementAt(from, left), at);
      left += 1;
    } else {
      putAt(to, elementAt(from, right), at);
      right += 1;
    }
  }
}

function smaller(one: i64, other: i64): i64 {
  return one < other ? one : other;
}

/** The elements of `items` in order, in it or in another array. Equal ones keep the order they have. */
export function sortStable<T>(items: T[], compare: Compare<T>): T[] {
  const length = lengthOf(items);
  for (let low: i64 = 0; low < length; low += SHORT) {
    insertionSort(items, [low, smaller(low + SHORT, length)], SHORT * SHORT, compare);
  }
  if (length <= SHORT) {
    return items;
  }
  let from = items;
  let to = listWith<T>(length);
  for (let at: i64 = 0; at < length; at += 1) {
    to.push(elementAt(items, at));
  }
  for (let width = SHORT; width < length; width *= 2) {
    for (let low: i64 = 0; low < length; low += 2 * width) {
      merge(
        from,
        to,
        [low, smaller(low + width, length), smaller(low + 2 * width, length)],
        compare,
      );
    }
    const merged = to;
    to = from;
    from = merged;
  }
  return from;
}

/** Moves the element at `root` down the heap that starts at `low` and has `length` elements. */
export function sink<T>(
  items: T[],
  low: i64,
  [root, length]: readonly [i64, i64],
  compare: Compare<T>,
): void {
  let parent = root;
  while (2 * parent + 1 < length) {
    let child = 2 * parent + 1;
    if (
      child + 1 < length &&
      compare(elementAt(items, low + child), elementAt(items, low + child + 1)) < 0
    ) {
      child += 1;
    }
    if (compare(elementAt(items, low + parent), elementAt(items, low + child)) >= 0) {
      return;
    }
    swap(items, low + parent, low + child);
    parent = child;
  }
}

function heapSort<T>(items: T[], low: i64, high: i64, compare: Compare<T>): void {
  const length = high - low;
  for (let root = (length >> 1) - 1; root >= 0; root -= 1) {
    sink(items, low, [root, length], compare);
  }
  for (let last = length - 1; last > 0; last -= 1) {
    swap(items, low, low + last);
    sink(items, low, [0, last], compare);
  }
}

/** Puts the elements at three places in order. */
function sortThree<T>(
  items: T[],
  [one, two, three]: readonly [i64, i64, i64],
  compare: Compare<T>,
): void {
  if (compare(elementAt(items, two), elementAt(items, one)) < 0) {
    swap(items, one, two);
  }
  if (compare(elementAt(items, three), elementAt(items, two)) < 0) {
    swap(items, two, three);
    if (compare(elementAt(items, two), elementAt(items, one)) < 0) {
      swap(items, one, two);
    }
  }
}

/** Puts a pivot near the median at `low`. */
function choosePivot<T>(items: T[], low: i64, high: i64, compare: Compare<T>): void {
  const middle = low + ((high - low) >> 1);
  if (high - low >= LONG) {
    sortThree(items, [low + 1, middle - 1, high - 2], compare);
    sortThree(items, [low + 2, middle + 1, high - 3], compare);
    sortThree(items, [middle - 1, middle, middle + 1], compare);
  }
  sortThree(items, [middle, low, high - 1], compare);
}

/** Moves what is less than the pivot, at `low`, before it. Gives its place and how many pairs it swapped. */
function partition<T>(items: T[], low: i64, high: i64, compare: Compare<T>): [i64, i64] {
  const pivot = elementAt(items, low);
  let left = low + 1;
  let right = high - 1;
  let swaps: i64 = 0;
  while (true) {
    while (left <= right && compare(elementAt(items, left), pivot) < 0) {
      left += 1;
    }
    while (left <= right && compare(elementAt(items, right), pivot) >= 0) {
      right -= 1;
    }
    if (left > right) {
      break;
    }
    swap(items, left, right);
    swaps += 1;
    left += 1;
    right -= 1;
  }
  swap(items, low, right);
  return [right, swaps];
}

/** Moves what is equal to the pivot, at `low`, to the start: nothing is less than it. Gives where the rest starts. */
function skipEqual<T>(items: T[], low: i64, high: i64, compare: Compare<T>): i64 {
  let next = low + 1;
  for (let at = low + 1; at < high; at += 1) {
    if (compare(elementAt(items, low), elementAt(items, at)) >= 0) {
      swap(items, at, next);
      next += 1;
    }
  }
  return next;
}

/** Swaps some elements of a run that a pattern split badly. */
function breakPattern<T>(items: T[], low: i64, high: i64): void {
  const quarter = (high - low) >> 2;
  if (high - low >= SHORT) {
    swap(items, low, low + quarter);
    swap(items, high - 1, high - 1 - quarter);
  }
}

/** Whether a run is in order after a few moves. */
function isFinished<T>(items: T[], low: i64, high: i64, compare: Compare<T>): boolean {
  return insertionSort(items, [low, high], FEW_MOVES, compare);
}

/** Sorts a run. `limit` is how many bad splits it may have before the heap finishes it. */
function sortRun<T>(items: T[], from: i64, high: i64, limit: i64, compare: Compare<T>): void {
  let low = from;
  let left = limit;
  while (high - low > SHORT) {
    choosePivot(items, low, high, compare);
    if (low > 0 && compare(elementAt(items, low - 1), elementAt(items, low)) >= 0) {
      low = skipEqual(items, low, high, compare);
      continue;
    }
    const [middle, swaps] = partition(items, low, high, compare);
    if (smaller(middle - low, high - middle) < (high - low) >> 3) {
      left -= 1;
      if (left <= 0) {
        heapSort(items, low, high, compare);
        return;
      }
      breakPattern(items, low, middle);
      breakPattern(items, middle + 1, high);
    } else if (
      swaps === 0 &&
      isFinished(items, low, middle, compare) &&
      isFinished(items, middle + 1, high, compare)
    ) {
      return;
    }
    sortRun(items, low, middle, left, compare);
    low = middle + 1;
  }
  insertionSort(items, [low, high], SHORT * SHORT, compare);
}

/** Sorts `items` in place with a quicksort that the patterns of the input do not defeat. */
export function sortUnstable<T>(items: T[], compare: Compare<T>): void {
  const length = lengthOf(items);
  let limit: i64 = 1;
  for (let left = length; left > 1; left >>= 1) {
    limit += 1;
  }
  sortRun(items, 0, length, limit, compare);
}
