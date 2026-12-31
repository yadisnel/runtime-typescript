// Compares rt:num with exact arithmetic of bigints, over random values and the limits.
import * as num from "rt:num";
import { decimal, i32, i64, u8, u32, u64 } from "rt:num";

type Mode = "half-even" | "half-up" | "half-down" | "up" | "down" | "ceil" | "floor";
const MODES: readonly Mode[] = ["half-even", "half-up", "half-down", "up", "down", "ceil", "floor"];
const TOP = 10n ** 28n;

let seed = 12345;
function next(limit: number): number {
  seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
  return Math.floor((seed / 0x80000000) * limit);
}

const wrong: string[] = [];
let checks = 0;
function same(what: string, got: string, expected: string): void {
  checks += 1;
  if (got !== expected && wrong.length < 25) {
    wrong.push(`${what}: ${got}, expected ${expected}`);
  }
}

function outcome(make: () => string): string {
  try {
    return make();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "other";
  }
}

const RANGE = "RangeError ERR_DECIMAL_RANGE";

function magnitude(n: bigint): bigint {
  return n < 0n ? -n : n;
}

/** n / 10^scale as a text. */
function plain(n: bigint, scale: number): string {
  const digits = magnitude(n).toString().padStart(scale + 1, "0");
  const whole = digits.slice(0, digits.length - scale);
  const rest = digits.slice(digits.length - scale);
  return `${n < 0n ? "-" : ""}${whole}${scale === 0 ? "" : `.${rest}`}`;
}

/** a / b rounded. */
function divided(a: bigint, b: bigint, mode: Mode): bigint {
  const isNegative = a < 0n !== b < 0n;
  const [x, y] = [magnitude(a), magnitude(b)];
  const low = x / y;
  const rest = x % y;
  if (rest === 0n) {
    return isNegative ? -low : low;
  }
  const twice = rest * 2n;
  let isUp = false;
  switch (mode) {
    case "half-even":
      isUp = twice > y || (twice === y && low % 2n === 1n);
      break;
    case "half-up":
      isUp = twice >= y;
      break;
    case "half-down":
      isUp = twice > y;
      break;
    case "up":
      isUp = true;
      break;
    case "down":
      break;
    case "ceil":
      isUp = !isNegative;
      break;
    case "floor":
      isUp = isNegative;
      break;
  }
  const result = isUp ? low + 1n : low;
  return isNegative ? -result : result;
}

/** What an exact result gives: its text, with fewer zeros at the end when they do not fit. */
function fitted(value: bigint, scaled: number): string {
  let n = value;
  let scale = scaled;
  while ((magnitude(n) >= TOP || scale > 28) && scale > 0 && n % 10n === 0n) {
    n /= 10n;
    scale -= 1;
  }
  return magnitude(n) >= TOP || scale > 28 ? RANGE : plain(n, scale);
}

interface Pair {
  n: bigint;
  scale: number;
}

function some(): Pair {
  const digits = [1, 2, 5, 9, 14, 18, 19, 20, 27, 28][next(10)] ?? 1;
  let n = 0n;
  const kind = next(8);
  if (kind === 0) {
    n = 10n ** BigInt(digits) - 1n;
  } else if (kind === 1) {
    n = 10n ** BigInt(digits - 1);
  } else {
    for (let i = 0; i < digits; i += 1) {
      n = n * 10n + BigInt(next(10));
    }
  }
  return { n: next(2) === 0 ? n : -n, scale: next(29) };
}

function decimals(): void {
  for (let round = 0; round < 6000; round += 1) {
    const a = some();
    const b = some();
    const [ta, tb] = [plain(a.n, a.scale), plain(b.n, b.scale)];
    const x = decimal.parse(ta);
    const y = decimal.parse(tb);
    const zero = a.n === 0n ? plain(0n, a.scale) : ta;
    same(`text ${ta}`, x.toString(), zero);
    const top = Math.max(a.scale, b.scale);
    const [na, nb] = [a.n * 10n ** BigInt(top - a.scale), b.n * 10n ** BigInt(top - b.scale)];
    same(`${ta} + ${tb}`, outcome(() => x.add(y).toString()), fitted(na + nb, top));
    same(`${ta} - ${tb}`, outcome(() => x.sub(y).toString()), fitted(na - nb, top));
    same(`${ta} * ${tb}`, outcome(() => x.mul(y).toString()), fitted(a.n * b.n, a.scale + b.scale));
    same(
      `${ta} <> ${tb}`,
      `${x.compare(y)} ${x.equals(y)} ${x.lt(y)} ${x.gte(y)}`,
      `${na < nb ? -1 : na > nb ? 1 : 0} ${na === nb} ${na < nb} ${na >= nb}`,
    );
    if (b.n !== 0n) {
      const got = outcome(() => x.rem(y).toString());
      const rest = na % nb;
      same(`${ta} % ${tb}`, got, fitted(rest, top));
      const scale = next(29);
      const mode = MODES[next(7)] ?? "down";
      const q = divided(na * 10n ** BigInt(scale), nb, mode);
      same(
        `${ta} / ${tb} to ${scale} ${mode}`,
        outcome(() => x.div(y, i32(scale), mode).toString()),
        magnitude(q) >= TOP ? RANGE : plain(q, scale),
      );
    }
    const scale = next(29);
    const mode = MODES[next(7)] ?? "down";
    const r = scale >= a.scale ? a.n : divided(a.n, 10n ** BigInt(a.scale - scale), mode);
    same(
      `round ${ta} to ${scale} ${mode}`,
      outcome(() => x.round(i32(scale), mode).toString()),
      magnitude(r) >= TOP ? RANGE : plain(r, Math.min(scale, a.scale)),
    );
    const fixed = scale >= a.scale ? a.n * 10n ** BigInt(scale - a.scale) : r;
    same(
      `fixed ${ta} to ${scale} ${mode}`,
      outcome(() => x.toFixed(i32(scale), mode)),
      plain(fixed, scale),
    );
    same(`number ${ta}`, `${x.toNumber()}`, `${a.n === 0n ? 0 : Number(ta)}`);
    const whole = divided(a.n, 10n ** BigInt(a.scale), mode);
    same(
      `i64 ${ta} ${mode}`,
      outcome(() => `${x.toI64(mode)}`),
      BigInt.asIntN(64, whole) === whole ? `${whole}` : "RangeError ERR_INT_RANGE",
    );
  }
}

function numbers(): void {
  for (let round = 0; round < 3000; round += 1) {
    const value =
      (next(2) === 0 ? 1 : -1) *
      (next(1000000) / [1, 8, 100, 1000, 3][next(5)]!) *
      10 ** (next(12) - 4);
    const scale = next(12);
    const mode = MODES[next(7)] ?? "down";
    // The exact value of the number, as a fraction.
    let den = 1n;
    let v = value;
    while (!Number.isInteger(v)) {
      v *= 2;
      den *= 2n;
    }
    const n = divided(BigInt(v) * 10n ** BigInt(scale), den, mode);
    same(
      `fromNumber ${value} ${scale} ${mode}`,
      outcome(() => decimal.fromNumber(value, i32(scale), mode).toString()),
      magnitude(n) >= TOP ? RANGE : plain(n, scale),
    );
  }
}

function integers(): void {
  const limits = [
    0n,
    1n,
    -1n,
    127n,
    128n,
    255n,
    256n,
    2n ** 31n,
    2n ** 31n - 1n,
    -(2n ** 31n),
    -(2n ** 31n) - 1n,
    2n ** 32n,
    2n ** 32n - 1n,
    2n ** 63n,
    2n ** 63n - 1n,
    -(2n ** 63n),
    -(2n ** 63n) - 1n,
    2n ** 64n,
    2n ** 64n - 1n,
    10n ** 30n,
    -(10n ** 30n),
  ];
  const bounded = (n: bigint, lo: bigint, hi: bigint): bigint => (n < lo ? lo : n > hi ? hi : n);
  const strict = (n: bigint, lo: bigint, hi: bigint): string =>
    n < lo || n > hi ? "RangeError ERR_INT_RANGE" : `${n}`;
  for (const base of limits) {
    for (const n of [base, base + 1n, base - 1n, base * 3n]) {
      const t = `${n}`;
      same(
        `i32 ${t}`,
        `${outcome(() => `${i32(n)}`)} ${i32.wrapping(n)} ${i32.saturating(n)} ${outcome(() => `${i32.parse(t)}`)} ${outcome(() => `${i32(t)}`)}`,
        `${strict(n, -(2n ** 31n), 2n ** 31n - 1n)} ${BigInt.asIntN(32, n)} ${bounded(n, -(2n ** 31n), 2n ** 31n - 1n)} ${strict(n, -(2n ** 31n), 2n ** 31n - 1n)} ${strict(n, -(2n ** 31n), 2n ** 31n - 1n)}`,
      );
      same(
        `i64 ${t}`,
        `${outcome(() => `${i64(n)}`)} ${i64.wrapping(n)} ${i64.saturating(n)} ${outcome(() => `${i64.parse(t)}`)} ${outcome(() => `${i64(t)}`)}`,
        `${strict(n, -(2n ** 63n), 2n ** 63n - 1n)} ${BigInt.asIntN(64, n)} ${bounded(n, -(2n ** 63n), 2n ** 63n - 1n)} ${strict(n, -(2n ** 63n), 2n ** 63n - 1n)} ${strict(n, -(2n ** 63n), 2n ** 63n - 1n)}`,
      );
      same(
        `u8 ${t}`,
        `${outcome(() => `${u8(n)}`)} ${u8.wrapping(n)} ${u8.saturating(n)} ${outcome(() => `${u8.parse(t)}`)}`,
        `${strict(n, 0n, 255n)} ${BigInt.asUintN(8, n)} ${bounded(n, 0n, 255n)} ${strict(n, 0n, 255n)}`,
      );
      same(
        `u32 ${t}`,
        `${outcome(() => `${u32(n)}`)} ${u32.wrapping(n)} ${u32.saturating(n)} ${outcome(() => `${u32.parse(t)}`)}`,
        `${strict(n, 0n, 2n ** 32n - 1n)} ${BigInt.asUintN(32, n)} ${bounded(n, 0n, 2n ** 32n - 1n)} ${strict(n, 0n, 2n ** 32n - 1n)}`,
      );
      same(
        `u64 ${t}`,
        `${outcome(() => `${u64(n)}`)} ${u64.wrapping(n)} ${u64.saturating(n)} ${outcome(() => `${u64.parse(t)}`)} ${outcome(() => `${u64(t)}`)}`,
        `${strict(n, 0n, 2n ** 64n - 1n)} ${BigInt.asUintN(64, n)} ${bounded(n, 0n, 2n ** 64n - 1n)} ${strict(n, 0n, 2n ** 64n - 1n)} ${strict(n, 0n, 2n ** 64n - 1n)}`,
      );
    }
  }
  const all = [0n, 1n, 2n, 3n, 7n, 2n ** 31n, 2n ** 32n - 1n, 2n ** 63n - 1n, 5n ** 20n];
  const signed = [...all, ...all.map((n) => -n), -(2n ** 63n)];
  const [lo, hi] = [-(2n ** 63n), 2n ** 63n - 1n];
  for (const p of signed) {
    for (const q of signed) {
      const [a, b] = [i64(p), i64(q)];
      const checked = (n: bigint): string => (n < lo || n > hi ? "null" : `${n}`);
      same(
        `${p} ${q} i64 ops`,
        [
          num.checkedAdd(a, b),
          num.checkedSub(a, b),
          num.checkedMul(a, b),
          num.wrappingAdd(a, b),
          num.wrappingSub(a, b),
          num.wrappingMul(a, b),
          num.saturatingAdd(a, b),
          num.saturatingSub(a, b),
          num.saturatingMul(a, b),
        ]
          .map((n) => `${n}`)
          .join(" "),
        [
          checked(p + q),
          checked(p - q),
          checked(p * q),
          `${BigInt.asIntN(64, p + q)}`,
          `${BigInt.asIntN(64, p - q)}`,
          `${BigInt.asIntN(64, p * q)}`,
          `${bounded(p + q, lo, hi)}`,
          `${bounded(p - q, lo, hi)}`,
          `${bounded(p * q, lo, hi)}`,
        ].join(" "),
      );
      if (q !== 0n && !(p === lo && q === -1n)) {
        const r = p % q;
        same(
          `${p} ${q} i64 div`,
          `${num.idiv(a, b)} ${num.irem(a, b)} ${num.imod(a, b)}`,
          `${p / q} ${r} ${r < 0n ? r + magnitude(q) : r}`,
        );
      }
      const [c, d] = [u64.wrapping(p), u64.wrapping(q)];
      const [cb, db] = [BigInt.asUintN(64, p), BigInt.asUintN(64, q)];
      const most = 2n ** 64n - 1n;
      const over = (n: bigint): string => (n < 0n || n > most ? "null" : `${n}`);
      same(
        `${cb} ${db} u64 ops`,
        [
          num.checkedAdd(c, d),
          num.checkedSub(c, d),
          num.checkedMul(c, d),
          num.wrappingMul(c, d),
          num.saturatingAdd(c, d),
          num.saturatingSub(c, d),
          num.saturatingMul(c, d),
        ]
          .map((n) => `${n}`)
          .join(" "),
        [
          over(cb + db),
          over(cb - db),
          over(cb * db),
          `${BigInt.asUintN(64, cb * db)}`,
          `${bounded(cb + db, 0n, most)}`,
          `${bounded(cb - db, 0n, most)}`,
          `${bounded(cb * db, 0n, most)}`,
        ].join(" "),
      );
      if (db !== 0n) {
        same(
          `${cb} ${db} u64 div`,
          `${num.idiv(c, d)} ${num.irem(c, d)} ${num.imod(c, d)}`,
          `${cb / db} ${cb % db} ${cb % db}`,
        );
      }
    }
    const a = i64(p);
    const bits = BigInt.asUintN(64, p).toString(2).padStart(64, "0");
    for (const n of [0, 1, 13, 63, 64, 65, -1, -65]) {
      const at = ((n % 64) + 64) % 64;
      same(
        `${p} rotated ${n}`,
        `${num.rotateLeft(a, i32(n))} ${num.rotateRight(a, i32(n))}`,
        `${BigInt.asIntN(64, BigInt(`0b${bits.slice(at)}${bits.slice(0, at)}`))} ${BigInt.asIntN(64, BigInt(`0b${bits.slice(64 - at)}${bits.slice(0, 64 - at)}`))}`,
      );
    }
    same(
      `${p} bits`,
      `${num.popcount(a)} ${num.leadingZeros(a)} ${num.trailingZeros(a)} ${num.isPowerOfTwo(a)}`,
      `${bits.replaceAll("0", "").length} ${p === 0n ? 64 : bits.indexOf("1")} ${p === 0n ? 64 : 63 - bits.lastIndexOf("1")} ${p > 0n && bits.replaceAll("0", "").length === 1}`,
    );
  }
}

function bigs(): void {
  for (let round = 0; round < 400; round += 1) {
    const [a, b, m] = [some().n * some().n, some().n * some().n + 1n, some().n];
    const g = num.bigintGcd(a, b);
    same(
      `gcd ${a} ${b}`,
      `${g >= 0n && (g === 0n ? a === 0n && b === 0n : a % g === 0n && b % g === 0n && num.bigintGcd(a / g, b / g) === 1n)}`,
      "true",
    );
    const positive = magnitude(a);
    const root = num.bigintSqrt(positive);
    same(
      `sqrt ${positive}`,
      `${root * root <= positive && (root + 1n) * (root + 1n) > positive}`,
      "true",
    );
    same(`bits ${a}`, `${num.bigintBitLength(a)}`, `${a === 0n ? 0 : positive.toString(2).length}`);
    for (const order of ["be", "le"] as const) {
      const bytes = num.bigintToBytes(a, order);
      same(`bytes ${a} ${order}`, `${num.bigintFromBytes(bytes, order)}`, `${a}`);
      const width = bytes.length * 8;
      same(
        `size ${a}`,
        `${BigInt.asIntN(width, a) === a && (bytes.length === 1 || BigInt.asIntN(width - 8, a) !== a)}`,
        "true",
      );
      same(
        `unsigned ${a}`,
        `${num.bigintFromBytes(bytes, order, false)}`,
        `${BigInt.asUintN(width, a)}`,
      );
    }
    if (m !== 0n) {
      const exp = next(40);
      let power = 1n;
      for (let i = 0; i < exp; i += 1) {
        power *= a;
      }
      const mod = magnitude(m);
      same(
        `pow ${a} ${exp} ${m}`,
        `${num.bigintModPow(a, BigInt(exp), m)}`,
        `${((power % mod) + mod) % mod}`,
      );
    }
  }
}

export function run(): string {
  decimals();
  numbers();
  integers();
  bigs();
  return [`${checks > 60000}`, ...wrong].join("\n");
}
