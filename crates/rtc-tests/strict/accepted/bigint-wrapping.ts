// milestone: M1
// Copyright (C) 2017 Josh Wolfe. All rights reserved.
// The vectors of `asIntN` and `asUintN` of test262, whose license is `crates/rt-std-lang/test262/test262.LICENSE`. Each row
// has the bits, the value and the result.
type Row = readonly [bits: number, value: bigint, result: bigint];

const signed: readonly Row[] = [
  [0, -2n, 0n],
  [0, -1n, 0n],
  [0, 0n, 0n],
  [0, 1n, 0n],
  [0, 2n, 0n],
  [1, -3n, -1n],
  [1, -2n, 0n],
  [1, -1n, -1n],
  [1, 0n, 0n],
  [1, 1n, -1n],
  [1, 2n, 0n],
  [1, 3n, -1n],
  [1, -123456789012345678901n, -1n],
  [1, -123456789012345678900n, 0n],
  [1, 123456789012345678900n, 0n],
  [1, 123456789012345678901n, -1n],
  [2, -3n, 1n],
  [2, -2n, -2n],
  [2, -1n, -1n],
  [2, 0n, 0n],
  [2, 1n, 1n],
  [2, 2n, -2n],
  [2, 3n, -1n],
  [2, -123456789012345678901n, -1n],
  [2, -123456789012345678900n, 0n],
  [2, 123456789012345678900n, 0n],
  [2, 123456789012345678901n, 1n],
  [8, 0xabn, -0x55n],
  [8, 0xabcdn, -0x33n],
  [8, 0xabcdef01n, 0x01n],
  [8, 0xabcdef0123456789abcdef0123n, 0x23n],
  [8, 0xabcdef0123456789abcdef0183n, -0x7dn],
  [64, 0xabcdef0123456789abcdefn, 0x0123456789abcdefn],
  [65, 0xabcdef0123456789abcdefn, -0xfedcba9876543211n],
  [200, 0xcffffffffffffffffffffffffffffffffffffffffffffffffffn, -0x00000000000000000000000000000000000000000000000001n],
  [201, 0xcffffffffffffffffffffffffffffffffffffffffffffffffffn, 0xffffffffffffffffffffffffffffffffffffffffffffffffffn],
  [200, 0xc89e081df68b65fedb32cffea660e55df9605650a603ad5fc54n, -0x761f7e209749a0124cd3001599f1aa2069fa9af59fc52a03acn],
  [201, 0xc89e081df68b65fedb32cffea660e55df9605650a603ad5fc54n, 0x89e081df68b65fedb32cffea660e55df9605650a603ad5fc54n],
];

const unsigned: readonly Row[] = [
  [0, -2n, 0n],
  [0, -1n, 0n],
  [0, 0n, 0n],
  [0, 1n, 0n],
  [0, 2n, 0n],
  [1, -3n, 1n],
  [1, -2n, 0n],
  [1, -1n, 1n],
  [1, 0n, 0n],
  [1, 1n, 1n],
  [1, 2n, 0n],
  [1, 3n, 1n],
  [1, -123456789012345678901n, 1n],
  [1, -123456789012345678900n, 0n],
  [1, 123456789012345678900n, 0n],
  [1, 123456789012345678901n, 1n],
  [2, -3n, 1n],
  [2, -2n, 2n],
  [2, -1n, 3n],
  [2, 0n, 0n],
  [2, 1n, 1n],
  [2, 2n, 2n],
  [2, 3n, 3n],
  [2, -123456789012345678901n, 3n],
  [2, -123456789012345678900n, 0n],
  [2, 123456789012345678900n, 0n],
  [2, 123456789012345678901n, 1n],
  [8, 0xabn, 0xabn],
  [8, 0xabcdn, 0xcdn],
  [8, 0xabcdef01n, 0x01n],
  [8, 0xabcdef0123456789abcdef0123n, 0x23n],
  [8, 0xabcdef0123456789abcdef0183n, 0x83n],
  [64, 0xabcdef0123456789abcdefn, 0x0123456789abcdefn],
  [65, 0xabcdef0123456789abcdefn, 0x10123456789abcdefn],
  [200, 0xbffffffffffffffffffffffffffffffffffffffffffffffffffn, 0x0ffffffffffffffffffffffffffffffffffffffffffffffffffn],
  [201, 0xbffffffffffffffffffffffffffffffffffffffffffffffffffn, 0x1ffffffffffffffffffffffffffffffffffffffffffffffffffn],
  [200, 0xb89e081df68b65fedb32cffea660e55df9605650a603ad5fc54n, 0x089e081df68b65fedb32cffea660e55df9605650a603ad5fc54n],
  [201, 0xb89e081df68b65fedb32cffea660e55df9605650a603ad5fc54n, 0x189e081df68b65fedb32cffea660e55df9605650a603ad5fc54n],
];

function check(name: string, rows: readonly Row[], wrap: (bits: number, value: bigint) => bigint): string {
  let right = 0;
  for (const [bits, value, result] of rows) {
    const got = wrap(bits, value);
    if (got === result) {
      right += 1;
    } else {
      console.log(name, bits, value, got, result);
    }
  }
  return `${name} ${right}/${rows.length}`;
}

console.log(check("asIntN", signed, (bits, value) => BigInt.asIntN(bits, value)));
console.log(check("asUintN", unsigned, (bits, value) => BigInt.asUintN(bits, value)));
