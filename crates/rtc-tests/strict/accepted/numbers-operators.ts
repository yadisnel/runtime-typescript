// milestone: M0
// Two integers of a type give one of that type, and an integer with a number gives a number.
const width: i32 = 6;
const height: i32 = 7;
const total: i64 = 100;
const flags: u8 = 0b1010;

const area: i32 = width * height;
const next: i32 = width + 1;
const sum: i64 = total + area;
const scaled: number = width * 1.5;
const power: number = width ** 2;
const kept: u8 = flags & 0b0010;
const shifted: i32 = width << 2;

let count: i32 = 0;
for (let i: i32 = 0; i < height; i++) {
  count += i;
}

console.log(area, next, sum, scaled, power, kept, shifted, count);
console.log(width < height, width === 6, total > 99.5, -width);
