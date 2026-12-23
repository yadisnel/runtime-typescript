// The elements of the twelve classes: what a write keeps, what a read gives, and the places that are not an element.
const lines: string[] = [];

const NUMBERS = [0, 1, -1, 1.5, 2.5, -1.5, 127, 128, 255, 256, -129, 32768, 65536, 2147483648, 4294967297, -4294967297,
  1e20, NaN, Infinity, -Infinity, 0.1, 65504, 65520, 5.960464477539063e-8, -0];

function shown(value: number): string {
  return Object.is(value, -0) ? "-0" : `${value}`;
}

function writes(): void {
  const int8 = new Int8Array(1);
  const uint8 = new Uint8Array(1);
  const clamped = new Uint8ClampedArray(1);
  const int16 = new Int16Array(1);
  const uint16 = new Uint16Array(1);
  const int32 = new Int32Array(1);
  const uint32 = new Uint32Array(1);
  const float16 = new Float16Array(1);
  const float32 = new Float32Array(1);
  const float64 = new Float64Array(1);
  for (const value of NUMBERS) {
    int8[0] = value;
    uint8[0] = value;
    clamped[0] = value;
    int16[0] = value;
    uint16[0] = value;
    int32[0] = value;
    uint32[0] = value;
    float16[0] = value;
    float32[0] = value;
    float64[0] = value;
    const kept = [int8[0], uint8[0], clamped[0], int16[0], uint16[0], int32[0], uint32[0], float16[0], float32[0], float64[0]];
    lines.push(kept.map((one) => shown(one!)).join(" "));
  }
}

function bigints(): void {
  const signed = new BigInt64Array(2);
  const unsigned = new BigUint64Array(2);
  for (const value of [0n, -1n, 9223372036854775807n, 9223372036854775808n, 18446744073709551617n, -(2n ** 70n) + 3n]) {
    signed[1] = value;
    unsigned[1] = value;
    lines.push(`${signed[1]} ${unsigned[1]} ${signed[0]} ${unsigned[2]}`);
  }
}

function places(): void {
  const values = new Float64Array([1, 2, 3]);
  let index = 2.5;
  lines.push(`${values[index]} ${values[-1]} ${values[3]} ${values[NaN]} ${values[1e300]} ${values[Infinity]}`);
  index = -0;
  lines.push(`${values[index]} ${values[4294967296]}`);
  values[3] = 9;
  values[-1] = 9;
  values[0.5] = 9;
  lines.push(`${values} ${values.length}`);
  for (let at = 0; at < values.length; at += 1) {
    values[at]! *= 2;
    values[at]!++;
  }
  lines.push(`${values}`);
  lines.push(`${(values[0] = 300)} ${values[0]} ${(new Uint8Array(1)[0] = 300)}`);
}

function shared(): void {
  const buffer = new ArrayBuffer(8);
  const words = new Uint16Array(buffer, 2, 2);
  const bytes = new Uint8Array(buffer);
  words[0] = 0x0201;
  words[1] = 0x0403;
  lines.push(`${bytes} ${words.byteOffset} ${words.byteLength} ${words.buffer === buffer}`);
  bytes[3] = 255;
  lines.push(`${words[0]} ${new Uint32Array(buffer, 4)[0]}`);
}

function either(which: boolean): string {
  const values: Uint8Array | Float64Array = which ? new Uint8Array(2) : new Float64Array(2);
  values[0] = 257.5;
  return `${values[0]} ${values[1]} ${values[2]}`;
}

export function run(): string {
  lines.length = 0;
  writes();
  bigints();
  places();
  shared();
  lines.push(either(true), either(false));
  return lines.join("\n");
}
