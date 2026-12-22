// milestone: M0
// Each integer type takes the literals of its range, its ends included.
const least: i32 = -2147483648;
const most: i32 = 2147483647;
const byte: u8 = 255;
const zero: u8 = 0;
const wide: u32 = 4294967295;
const long: i64 = 9007199254740991;
const longer: u64 = 9007199254740991;
const hex: u8 = 0xff;
const whole: i32 = 3.0;
const half: f32 = 0.5;
const sizes: u8[] = [1, 2, 3];
console.log(least, most, byte, zero, wide);
console.log(long, longer, hex, whole, half);
console.log(sizes.length);
