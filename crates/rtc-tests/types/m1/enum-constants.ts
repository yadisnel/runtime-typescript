const BASE = 4;
const SHIFTED = BASE << 2;
const LABEL = "label";
const COUNT = "abc".length;

enum Constants {
  First = 1,
  Second = First * 2 + SHIFTED,
  Third = ~First | 8,
  Fourth = Second ** 2 % 7,
  Fifth = -Third >>> 1,
  Text = `${LABEL}-${First}`,
  Joined = LABEL + 2,
  Masks = (First & 3) ^ (+Second >> 1) | (Third - 1) / 2,
  Infinite = `${1 / 0} ${-1 / 0} ${0 / 0} ${0.5}`,
  NotNumber = -LABEL,
}

enum Computed {
  Length = COUNT,
  Next,
  Words = `${COUNT}`,
  Mixed = "a" + COUNT,
}

const enum Fixed {
  One = 1,
  Two = One + BASE,
  Random = Math.floor(2.5),
}

export { Constants, Computed, Fixed };
