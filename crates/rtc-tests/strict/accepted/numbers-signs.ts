// milestone: M1
// `/` and `%` on every integer type, with the four pairs of signs where the type has them. `/` gives a number, whose
// `-0` and fractions are those of JavaScript, and `%` keeps the type and takes the sign of the dividend.
function smalls(a: i32, b: i32): string {
  const quotient: number = a / b;
  const rest: i32 = a % b;
  return `${a} ${b}: ${quotient} ${rest}`;
}

function longs(a: i64, b: i64): string {
  const quotient: number = a / b;
  const rest: i64 = a % b;
  return `${a} ${b}: ${quotient} ${rest}`;
}

function bytes(a: u8, b: u8): string {
  const quotient: number = a / b;
  const rest: u8 = a % b;
  return `${a} ${b}: ${quotient} ${rest}`;
}

function words(a: u32, b: u32): string {
  const quotient: number = a / b;
  const rest: u32 = a % b;
  return `${a} ${b}: ${quotient} ${rest}`;
}

function wides(a: u64, b: u64): string {
  const quotient: number = a / b;
  const rest: u64 = a % b;
  return `${a} ${b}: ${quotient} ${rest}`;
}

console.log(smalls(17, 5), smalls(-17, 5), smalls(17, -5), smalls(-17, -5));
console.log(smalls(-2147483648, 2147483647), smalls(2147483647, -2147483648), smalls(-2147483648, 3));
console.log(longs(17, 5), longs(-17, 5), longs(17, -5), longs(-17, -5));
console.log(longs(-9007199254740991, 1024), longs(9007199254740991, -1024));
console.log(bytes(255, 2), bytes(2, 255), bytes(254, 127));
console.log(words(4294967295, 2), words(2, 4294967295), words(4294967294, 2147483647));
console.log(wides(9007199254740991, 2), wides(2, 9007199254740991));

const zero: i32 = 0;
const minusFive: i32 = -5;
const divided = zero / minusFive;
console.log(Object.is(divided, -0), 1 / divided);
