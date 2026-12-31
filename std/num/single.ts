// The `f32` of a `bigint`, on the server and in the browser.

/** How many bits an `f32` needs of an integer to round it once: those of its fraction, and some below them. */
const BITS_OF_SINGLE = 30;

/** The `f32` nearest to `value`. One of `Number` first would round it twice. */
export function single(value: bigint): number {
  const size = value < 0n ? -value : value;
  const extra = size.toString(2).length - BITS_OF_SINGLE;
  if (extra <= 0) {
    return Math.fround(Number(value));
  }
  const kept = size >> BigInt(extra);
  // The bits left out count only in that there are some.
  const sticky = kept << BigInt(extra) === size ? kept : kept | 1n;
  const near = Math.fround(Math.fround(Number(sticky)) * 2 ** extra);
  return value < 0n ? -near : near;
}
