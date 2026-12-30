// The members of `Math` (`contracts/language/api-number-math.md`). What a machine computes with one instruction and the
// functions of `rt-libm` come from `native.ts`. The rules for the names are those of `array.ts`.

import {
  mathAbs,
  mathAcos,
  mathAcosh,
  mathAsin,
  mathAsinh,
  mathAtan,
  mathAtan2,
  mathAtanh,
  mathCbrt,
  mathCeil,
  mathClz32,
  mathCos,
  mathCosh,
  mathExp,
  mathExpm1,
  mathF16round,
  mathFloor,
  mathFround,
  mathHypot,
  mathImul,
  mathLog,
  mathLog10,
  mathLog1p,
  mathLog2,
  mathMax,
  mathMin,
  mathRandom,
  mathSin,
  mathSinh,
  mathSqrt,
  mathTan,
  mathTanh,
  mathTrunc,
} from "./native.ts";

export const E = 2.718281828459045;
export const LN10 = 2.302585092994046;
export const LN2 = 0.6931471805599453;
export const LOG10E = 0.4342944819032518;
export const LOG2E = 1.4426950408889634;
export const PI = 3.141592653589793;
export const SQRT1_2 = 0.7071067811865476;
export const SQRT2 = 1.4142135623730951;

export function abs(x: number): number {
  return mathAbs(x);
}

export function acos(x: number): number {
  return mathAcos(x);
}

export function acosh(x: number): number {
  return mathAcosh(x);
}

export function asin(x: number): number {
  return mathAsin(x);
}

export function asinh(x: number): number {
  return mathAsinh(x);
}

export function atan(x: number): number {
  return mathAtan(x);
}

export function atan2(y: number, x: number): number {
  return mathAtan2(y, x);
}

export function atanh(x: number): number {
  return mathAtanh(x);
}

export function cbrt(x: number): number {
  return mathCbrt(x);
}

export function ceil(x: number): number {
  return mathCeil(x);
}

export function clz32(x: number): number {
  return mathClz32(x);
}

export function cos(x: number): number {
  return mathCos(x);
}

export function cosh(x: number): number {
  return mathCosh(x);
}

export function exp(x: number): number {
  return mathExp(x);
}

export function expm1(x: number): number {
  return mathExpm1(x);
}

export function f16round(x: number): number {
  return mathF16round(x);
}

export function floor(x: number): number {
  return mathFloor(x);
}

export function fround(x: number): number {
  return mathFround(x);
}

export function hypot$2(x: number, y: number): number {
  return mathHypot(x, y);
}

/** The square root of the sum of the squares, each divided by the largest so that none overflows. */
export function hypot(...values: number[]): number {
  let largest = 0;
  let hasInfinity = false;
  for (const value of values) {
    const magnitude = mathAbs(value);
    hasInfinity = hasInfinity || magnitude === Infinity;
    largest = mathMax(largest, magnitude);
  }
  if (hasInfinity) {
    return Infinity;
  }
  if (largest === 0) {
    return 0;
  }
  // Kahan's sum, which keeps what each addition loses.
  let sum = 0;
  let lost = 0;
  for (const value of values) {
    const part = value / largest;
    const added = part * part - lost;
    const next = sum + added;
    lost = next - sum - added;
    sum = next;
  }
  return mathSqrt(sum) * largest;
}

export function imul(x: number, y: number): number {
  return mathImul(x, y);
}

export function log(x: number): number {
  return mathLog(x);
}

export function log10(x: number): number {
  return mathLog10(x);
}

export function log1p(x: number): number {
  return mathLog1p(x);
}

export function log2(x: number): number {
  return mathLog2(x);
}

export function max$2(x: number, y: number): number {
  return mathMax(x, y);
}

export function max(...values: number[]): number {
  let largest = -Infinity;
  for (const value of values) {
    largest = mathMax(largest, value);
  }
  return largest;
}

export function min$2(x: number, y: number): number {
  return mathMin(x, y);
}

export function min(...values: number[]): number {
  let least = Infinity;
  for (const value of values) {
    least = mathMin(least, value);
  }
  return least;
}

export function pow(x: number, y: number): number {
  return x ** y;
}

export function random(): number {
  return mathRandom();
}

/** The nearest whole number, and the larger one of two at the same distance. */
export function round(x: number): number {
  const below = mathFloor(x);
  // The one above of a number from -0.5 to 0 is -0.
  return x - below >= 0.5 ? mathCeil(x) : below;
}

export function sign(x: number): number {
  if (x > 0) {
    return 1;
  }
  return x < 0 ? -1 : x;
}

export function sin(x: number): number {
  return mathSin(x);
}

export function sinh(x: number): number {
  return mathSinh(x);
}

export function sqrt(x: number): number {
  return mathSqrt(x);
}

export function tan(x: number): number {
  return mathTan(x);
}

export function tanh(x: number): number {
  return mathTanh(x);
}

export function trunc(x: number): number {
  return mathTrunc(x);
}
