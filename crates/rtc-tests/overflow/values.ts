// What fits gives the same in every build, at the ends of each range too.
export function run(): string {
  const least: i32 = -2147483648;
  const most: i32 = 2147483647;
  const long: i64 = 9223372036854775807;
  const longLeast: i64 = -9223372036854775808;
  const longest: u64 = 18446744073709551615;
  const word: u32 = 4294967295;
  const byte: u8 = 255;
  const single: f32 = 0.5;
  let out = `${least} ${most} ${long} ${longLeast} ${longest} ${word} ${byte} ${single}`;

  const total: i64 = most + word;
  const mixed: number = most * 2.5;
  out += `\n${total} ${mixed} ${byte + least - least} ${-most} ${least + 1}`;
  out += `\n${-7 / 2} ${most / 2} ${long / long} ${least % 10} ${longest % 10} ${byte % 7} ${single + single}`;

  const seven: i32 = -7;
  const two: i32 = 2;
  out += `\n${seven / two} ${seven % two} ${seven ** two} ${seven * two} ${seven - two}`;

  const mask: i64 = 4294967296;
  out += `\n${mask << 3} ${mask >> 32} ${longLeast >> 63} ${longLeast >>> 63} ${long & 255} ${mask | 1} ${long ^ long}`;
  out += `\n${word >> 4} ${word << 4} ${~word} ${~byte} ${byte << 1} ${seven >>> 28} ${seven >> 1} ${~seven}`;

  const size: number = 6;
  out += `\n${seven & size} ${size | two} ${size >>> two} ${~size} ${two << size}`;
  return out;
}
