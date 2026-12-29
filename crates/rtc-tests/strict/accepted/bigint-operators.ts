// milestone: M1
// A `bigint` with each operator that takes one, its literals in every base, and the two ways to use one with a number: a
// comparison, which takes both, and a conversion written in the code.
const seconds: bigint = 86_400n;
const days = 365;
const mask = 0xffn;
const parts: readonly bigint[] = [0b101n, 0o17n, 0x1fn, 1_000_000_000_000_000_000_000n];

console.log(seconds + 1n, seconds - 1n, seconds * 2n, seconds / 7n, seconds % 7n, 2n ** 100n);
console.log(-seconds / 7n, -seconds % 7n, -seconds, ~seconds);
console.log(seconds & mask, seconds | mask, seconds ^ mask, seconds << 3n, -seconds >> 3n);
console.log(parts.join(" "));

console.log(seconds > days, seconds < 86_400.5, 2n >= 2, 2n <= 1.5, seconds === 86_400n, seconds !== 1n);
console.log(seconds * BigInt(days), Number(seconds) * days);

let count = 9_007_199_254_740_991n;
count++;
count += 1n;
console.log(count, typeof count, count === 9_007_199_254_740_993n);
count--;
const none = count - count;
console.log(count, count ? "some" : "none", none ? "some" : "none");
console.log(`${count} is ${count.toString().length} digits long`);

function described(value: number | bigint): string {
  const negated = -value;
  const inverted = ~value;
  return `${typeof negated} ${negated} ${inverted}`;
}
console.log(described(12), described(12n), described(-2.5), described(2n ** 70n));
