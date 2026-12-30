import { wholeOf } from "./native.ts";

/** The weight of each of the first letters that two texts share, and how many of them count. */
const PREFIX_WEIGHT = 0.1;
const PREFIX_LETTERS = 4;

function pointsOf(s: string): string[] {
  const out: string[] = [];
  for (const c of s) {
    out.push(c);
  }
  return out;
}

/**
 * How many code points to add, take out or change to make `b` of `a`.
 * @example
 * ```ts
 * console.log(levenshtein("kitten", "sitting")); // 3
 * ```
 */
export function levenshtein(a: string, b: string): i64 {
  const from = pointsOf(a);
  const to = pointsOf(b);
  // The distances from the start of `a` that is read to each start of `b`.
  const row = [0];
  for (let i = 1; i <= to.length; i += 1) {
    row.push(i);
  }
  for (let i = 0; i < from.length; i += 1) {
    let corner = i;
    let left = i + 1;
    row[0] = left;
    for (let j = 1; j <= to.length; j += 1) {
      const above = row[j] ?? 0;
      const change = corner + (from[i] === to[j - 1] ? 0 : 1);
      left = Math.min(Math.min(above, left) + 1, change);
      corner = above;
      row[j] = left;
    }
  }
  return wholeOf(row[to.length] ?? 0);
}

/** The code points of `from` that `to` has too, near the same place, each one once. */
function shared(from: readonly string[], to: readonly string[], reach: number): string[] {
  const isTaken = to.map(() => false);
  const out: string[] = [];
  for (let i = 0; i < from.length; i += 1) {
    const end = Math.min(i + reach + 1, to.length);
    for (let j = Math.max(i - reach, 0); j < end; j += 1) {
      const c = to[j];
      if (c !== undefined && isTaken[j] === false && c === from[i]) {
        isTaken[j] = true;
        out.push(c);
        break;
      }
    }
  }
  return out;
}

/**
 * How alike two texts are by Jaro-Winkler, from 0 to 1.
 * @example
 * ```ts
 * console.log(similarity("colour", "colour")); // 1
 * console.log(similarity("colour", "color") > 0.9); // true
 * ```
 */
export function similarity(a: string, b: string): f64 {
  const from = pointsOf(a);
  const to = pointsOf(b);
  if (from.length === 0 || to.length === 0) {
    return from.length === to.length ? 1 : 0;
  }
  const reach = Math.max(Math.floor(Math.max(from.length, to.length) / 2) - 1, 0);
  const one = shared(from, to, reach);
  const other = shared(to, from, reach);
  if (one.length === 0) {
    return 0;
  }
  const moved = one.filter((c, i) => c !== other[i]).length / 2;
  const jaro =
    (one.length / from.length + one.length / to.length + (one.length - moved) / one.length) / 3;
  let prefix = 0;
  while (prefix < PREFIX_LETTERS && prefix < from.length && from[prefix] === to[prefix]) {
    prefix += 1;
  }
  return jaro + prefix * PREFIX_WEIGHT * (1 - jaro);
}
