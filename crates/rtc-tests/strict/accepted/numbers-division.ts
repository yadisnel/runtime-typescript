// milestone: M0
// `/` gives a number with its fraction; `%` keeps the integer type and the sign of the dividend.
const seven: i32 = 7;
const minusSeven: i32 = -7;
const two: i32 = 2;
const longSeven: i64 = -7;
const longTwo: i64 = 2;
const byteSeven: u8 = 7;
const byteTwo: u8 = 2;
const wordSeven: u32 = 7;
const wordTwo: u32 = 2;
const unsignedSeven: u64 = 7;
const unsignedTwo: u64 = 2;

const quotient: number = minusSeven / two;
const rest: i32 = minusSeven % two;
const longRest: i64 = longSeven % longTwo;
const byteRest: u8 = byteSeven % byteTwo;
const wordRest: u32 = wordSeven % wordTwo;
const unsignedRest: u64 = unsignedSeven % unsignedTwo;

console.log(seven / two, quotient, longSeven / longTwo);
console.log(byteSeven / byteTwo, wordSeven / wordTwo, unsignedSeven / unsignedTwo);
console.log(seven % two, rest, longRest, byteRest, wordRest, unsignedRest);
