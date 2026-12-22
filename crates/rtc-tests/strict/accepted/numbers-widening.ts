// milestone: M0
// A number becomes one of a wider type on its own when no value is lost.
const byte: u8 = 200;
const int: i32 = -7;
const word: u32 = 4000000000;
const single: f32 = 1.5;

const byteAsInt: i32 = byte;
const byteAsLong: i64 = byte;
const byteAsWord: u32 = byte;
const byteAsUnsigned: u64 = byte;
const byteAsSingle: f32 = byte;
const byteAsNumber: number = byte;
const intAsLong: i64 = int;
const intAsNumber: number = int;
const wordAsLong: i64 = word;
const wordAsUnsigned: u64 = word;
const wordAsNumber: number = word;
const singleAsNumber: number = single;

function twice(value: number): number {
  return value * 2;
}

console.log(byteAsInt, byteAsLong, byteAsWord, byteAsUnsigned, byteAsSingle, byteAsNumber);
console.log(intAsLong, intAsNumber, wordAsLong, wordAsUnsigned, wordAsNumber, singleAsNumber);
console.log(twice(int), twice(byte));
