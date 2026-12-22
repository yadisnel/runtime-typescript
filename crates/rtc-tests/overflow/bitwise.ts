// Each bitwise operator on every width, and on `number` with the conversions of ECMAScript.
function i32Bits(a: i32, b: i32): string {
  return `${a & b} ${a | b} ${a ^ b} ${~a} ${a << b} ${a >> b} ${a >>> b}`;
}
function u32Bits(a: u32, b: u32): string {
  return `${a & b} ${a | b} ${a ^ b} ${~a} ${a << b} ${a >> b} ${a >>> b}`;
}
function i64Bits(a: i64, b: i64): string {
  return `${a & b} ${a | b} ${a ^ b} ${~a} ${a << b} ${a >> b} ${a >>> b}`;
}
function u64Bits(a: u64, b: u64): string {
  return `${a & b} ${a | b} ${a ^ b} ${~a} ${a << b} ${a >> b} ${a >>> b}`;
}
function u8Bits(a: u8, b: u8): string {
  return `${a & b} ${a | b} ${a ^ b} ${~a} ${a << b} ${a >> b} ${a >>> b}`;
}
function numberBits(a: number, b: number): string {
  return `${a & b} ${a | b} ${a ^ b} ${~a} ${a << b} ${a >> b} ${a >>> b}`;
}
export function run(): string {
  return [
    i32Bits(-2147483648, 31),
    i32Bits(-7, 33),
    i32Bits(2147483647, 1),
    u32Bits(4294967295, 31),
    u32Bits(2147483648, 1),
    u32Bits(305419896, 36),
    i64Bits(-9223372036854775808, 63),
    i64Bits(-7, 65),
    i64Bits(9223372036854775807, 33),
    u64Bits(18446744073709551615, 63),
    u64Bits(9223372036854775808, 1),
    u64Bits(81985529216486895, 68),
    u8Bits(255, 7),
    u8Bits(128, 1),
    u8Bits(90, 9),
    numberBits(-1, 31),
    numberBits(4294967296.5, 1),
    numberBits(2147483648, 33),
    numberBits(-2147483649.9, 4),
    numberBits(NaN, 3),
    numberBits(1e21, 0),
  ].join("\n");
}
