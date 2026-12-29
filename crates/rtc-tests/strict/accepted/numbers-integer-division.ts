// milestone: M1
// `idiv` gives the whole part of the quotient, towards zero, and `irem` what is left, in the type of the two operands.
import { idiv, irem } from "rt:num";

function smalls(a: i32, b: i32): string {
  const quotient: i32 = idiv(a, b);
  const rest: i32 = irem(a, b);
  return `${quotient} ${rest} ${quotient * b + rest === a}`;
}

function longs(a: i64, b: i64): string {
  const quotient: i64 = idiv(a, b);
  const rest: i64 = irem(a, b);
  return `${quotient} ${rest} ${quotient * b + rest === a}`;
}

function bytes(a: u8, b: u8): string {
  const quotient: u8 = idiv(a, b);
  const rest: u8 = irem(a, b);
  return `${quotient} ${rest}`;
}

function words(a: u32, b: u32): string {
  const quotient: u32 = idiv(a, b);
  const rest: u32 = irem(a, b);
  return `${quotient} ${rest}`;
}

function wides(a: u64, b: u64): string {
  const quotient: u64 = idiv(a, b);
  const rest: u64 = irem(a, b);
  return `${quotient} ${rest}`;
}

console.log(smalls(17, 5), smalls(-17, 5), smalls(17, -5), smalls(-17, -5));
console.log(smalls(-2147483648, 2147483647), smalls(-2147483648, 3), smalls(2, -3));
console.log(longs(17, 5), longs(-17, 5), longs(17, -5), longs(-17, -5));
console.log(longs(-9007199254740991, 1024), longs(9007199254740991, -1000));
console.log(bytes(255, 2), bytes(2, 255), bytes(254, 127));
console.log(words(4294967295, 2), words(2, 4294967295), words(4294967294, 2147483647));
console.log(wides(9007199254740991, 2), wides(2, 9007199254740991));
