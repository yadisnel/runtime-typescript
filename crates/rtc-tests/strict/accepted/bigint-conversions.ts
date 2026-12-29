// milestone: M1
// Copyright (C) 2017 Caio Lima. All rights reserved.
// Copyright (C) 2017 Robin Templeton. All rights reserved.
// Copyright (C) 2017 The V8 project authors. All rights reserved.
// Copyright (C) 2018 Igalia, S.L. All rights reserved.
// Copyright (C) 2020 Rick Waldron. All rights reserved.
// Copyright 2017 Robin Templeton. All rights reserved.
// `BigInt()` of texts and numbers, and `toString` with a radix: the vectors of test262, whose license is
// `crates/rt-std-lang/test262/test262.LICENSE`.
const texts: readonly (readonly [text: string, value: bigint])[] = [
  ["0b1111", 15n],
  ["0b10", 2n],
  ["0b0", 0n],
  ["0b1", 1n],
  ["0B1111", 15n],
  ["0B10", 2n],
  ["0B0", 0n],
  ["0B1", 1n],
  ["10", 10n],
  ["18446744073709551616", 18446744073709551616n],
  ["7", 7n],
  ["88", 88n],
  ["900", 900n],
  ["-10", -10n],
  ["-18446744073709551616", -18446744073709551616n],
  ["-7", -7n],
  ["-88", -88n],
  ["-900", -900n],
  ["0xa", 10n],
  ["0xff", 255n],
  ["0xfabc", 64188n],
  ["0xfffffffffffffffffff", 75557863725914323419135n],
  ["0Xa", 10n],
  ["0Xff", 255n],
  ["0Xfabc", 64188n],
  ["0Xfffffffffffffffffff", 75557863725914323419135n],
  ["0o7", 7n],
  ["0o10", 8n],
  ["0o20", 16n],
  ["0O7", 7n],
  ["0O10", 8n],
  ["0O20", 16n],
  ["", 0n],
  [" ", 0n],
  ["   0b1111", 15n],
  ["18446744073709551616   ", 18446744073709551616n],
  ["   7   ", 7n],
  ["   -197   ", -197n],
  ["     ", 0n],
];
const wrongTexts: readonly string[] = [
  "10n",
  "10x",
  "10b",
  "10.5",
  "0b",
  "-0x1",
  "-0XFFab",
  "0oa",
  "000 12",
  "0o",
  "0x",
  "00o",
  "00b",
  "00x",
];
const whole: readonly (readonly [number: number, value: bigint])[] = [
  [Number.MAX_SAFE_INTEGER, 9007199254740991n],
  [-Number.MAX_SAFE_INTEGER, -9007199254740991n],
  [Number.MAX_SAFE_INTEGER + 1, 9007199254740992n],
  [-Number.MAX_SAFE_INTEGER - 1, -9007199254740992n],
  [Number.MAX_SAFE_INTEGER + 2, 9007199254740992n],
  [-Number.MAX_SAFE_INTEGER - 2, -9007199254740992n],
  [Number.MAX_SAFE_INTEGER + 3, 9007199254740994n],
  [-Number.MAX_SAFE_INTEGER - 3, -9007199254740994n],
];
const notWhole: readonly number[] = [
  0.00005,
  -0.00005,
  0.1,
  -0.1,
  1.1,
  -1.1,
  Number.MIN_VALUE,
  NaN,
  Infinity,
  -Infinity,
];

/** The name of the error that `run` throws, or what it gives. */
function told(run: () => unknown): string {
  try {
    return String(run());
  } catch (error) {
    return error instanceof Error ? error.name : "no error";
  }
}

console.log(texts.filter(([text, value]) => BigInt(text) === value).length, texts.length);
console.log(wrongTexts.map((text) => told(() => BigInt(text))).join(" "));
console.log(whole.filter(([number, value]) => BigInt(number) === value).length, whole.length);
console.log(notWhole.map((number) => told(() => BigInt(number))).join(" "));

let radixes = 0;
for (let radix = 2; radix <= 36; radix++) {
  if (0n.toString(radix) === "0" && (-1n).toString(radix) === "-1" && 1n.toString(radix) === "1") {
    radixes += 1;
  }
}
console.log(radixes);
let digits = 0;
for (let radix = 11; radix <= 36; radix++) {
  for (let i = 10n; i < radix; i++) {
    if (i.toString(radix) === String.fromCharCode(Number(i + 87n))) {
      digits += 1;
    }
  }
}
console.log(digits);
for (const radix of [0, 1, 37]) {
  console.log(told(() => 0n.toString(radix)), told(() => (-1n).toString(radix)), told(() => 1n.toString(radix)));
}
