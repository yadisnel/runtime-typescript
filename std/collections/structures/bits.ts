// Counts of the bits of a word. Each half is counted apart, so no sum reaches the sign.

const HALF_BITS: i64 = 32;
const HALF: i64 = 0xffffffff;

/** The number of bits of `half`, 32 of them, that are 1. */
function bitsInHalf(half: i64): i64 {
  const pairs = half - ((half >> 1) & 0x55555555);
  const nibbles = (pairs & 0x33333333) + ((pairs >> 2) & 0x33333333);
  const bytes = (nibbles + (nibbles >> 4)) & 0x0f0f0f0f;
  return ((bytes * 0x01010101) & HALF) >> 24;
}

/** The number of bits of `word` that are 1. */
export function bitsIn(word: i64): i64 {
  return bitsInHalf(word & HALF) + bitsInHalf((word >> HALF_BITS) & HALF);
}

/** The number of zeros below the lowest bit of `half` that is 1. */
function zerosInHalf(half: i64): i64 {
  return bitsInHalf((half & -half) - 1);
}

/** The number of zeros below the lowest bit of `word` that is 1, which has one. */
export function zerosBelow(word: i64): i64 {
  const low = word & HALF;
  return low === 0 ? HALF_BITS + zerosInHalf((word >> HALF_BITS) & HALF) : zerosInHalf(low);
}
