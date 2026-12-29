// Every function of `rt:num` in the build gives what it gives when the program runs (022 FR-008).
import {
  abs, bigintBitLength, bigintFromBytes, bigintGcd, bigintModPow, bigintSqrt, bigintToBytes, byteSwap, checkedAdd,
  checkedMul, checkedSub, clamp, decimal, f32, f64, i32, i64, idiv, imod, irem, isPowerOfTwo, leadingZeros, popcount,
  rotateLeft, rotateRight, saturatingAdd, saturatingMul, saturatingSub, trailingZeros, u32, u64, u8, wrappingAdd,
  wrappingMul, wrappingSub,
} from "rt:num";

const operations = (): string => {
  const [most, seven] = [i32.MAX, i32(-7)];
  const values = [
    idiv(seven, i32(2)), irem(seven, i32(2)), imod(seven, i32(2)), checkedAdd(most, i32(1)), checkedSub(most, i32(1)),
    checkedMul(most, i32(2)), wrappingAdd(most, i32(1)), wrappingSub(i32.MIN, i32(1)), wrappingMul(most, i32(2)),
    saturatingAdd(most, i32(1)), saturatingSub(i32.MIN, i32(1)), saturatingMul(most, i32(-2)), popcount(u8(255)),
    leadingZeros(u32(1)), trailingZeros(i64(8)), rotateLeft(u8(129), i32(1)), rotateRight(u8(129), i32(1)),
    byteSwap(u32(1)), isPowerOfTwo(u64(64)), abs(seven), clamp(i32(12), i32(0), i32(9)),
  ];
  return values.map((value) => `${value}`).join(" ");
};

const conversions = (): string => {
  const refused = i32.tryParse("2147483648");
  const values = [
    i32("-5"), i32.wrapping(4294967295n), i32.saturating(1e10), i32.parse("-ff", i32(16)), refused.ok, i64.MIN, i64.MAX,
    i64.parse("9007199254740993"), u8.wrapping(257), u8.saturating(-1), u32.parse("4294967295"), u32.wrapping(-1),
    u64.MAX, u64.saturating(-1), f32(0.1), f64("2.5"),
  ];
  return values.map((value) => `${value}`).join(" ");
};

const bigints = (): string => {
  const bytes = bigintToBytes(258n);
  const values = [
    bigintModPow(3n, 200n, 1000007n), bigintGcd(48n, 36n), bigintSqrt(10n ** 40n), bigintBitLength(255n), bytes.join(),
    bigintFromBytes(bytes, "le"), bigintFromBytes(new Uint8Array([255]), "be", true),
  ];
  return values.map((value) => `${value}`).join(" ");
};

const decimals = (): string => {
  const [price, half] = [decimal.parse("-12.505"), decimal.from("0.5")];
  const values = [
    price.add(half), price.sub(half), price.mul(half), price.div(decimal.from("3"), i32(4)), price.rem(half), price.neg(),
    price.abs(), price.round(i32(2), "half-even"), price.compare(half), price.equals(price), price.lt(half),
    price.lte(half), price.gt(half), price.gte(half), decimal.ZERO.isZero(), price.sign(), price.scale,
    price.toFixed(i32(1)), price.toNumber(), decimal.ONE.toI64(), decimal.fromNumber(0.125, i32(2)),
    decimal.tryParse("x").ok, JSON.stringify(price),
  ];
  return values.map((value) => `${value}`).join(" ");
};

const every = (): string[] => [operations(), conversions(), bigints(), decimals()];

const built = comptime(every);
const price = comptime(() => decimal.parse("1234.5"));

export function run(): string {
  const ran = every();
  const other = built.filter((line, index) => line !== ran[index]);
  return `${built.join("\n")}\n${price.format("en-US")}\ndifferent: ${other.length}`;
}
