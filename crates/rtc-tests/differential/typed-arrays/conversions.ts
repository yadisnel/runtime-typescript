// What each typed array keeps of a number, and its methods.

const VALUES = [0, -0, 1.5, 2.5, -1.5, 127, 128, 255, 256, -129, 65535.9, 2 ** 31, 2 ** 32 + 3, -(2 ** 33) - 1, 1e300, NaN, Infinity];

export function run(): string {
  const lines = [
    new Int8Array(VALUES).join(),
    new Uint8Array(VALUES).join(),
    new Uint8ClampedArray(VALUES).join(),
    new Int16Array(VALUES).join(),
    new Uint16Array(VALUES).join(),
    new Int32Array(VALUES).join(),
    new Uint32Array(VALUES).join(),
    new Float32Array(VALUES).join(),
    new Float64Array(VALUES).join(),
  ];
  const bytes = Uint8Array.from([5, 1, 4, 2, 3]);
  const part = bytes.subarray(1, -1);
  part[0] = 300;
  part[9] = 1;
  lines.push(`${bytes.join()} ${part.join()} ${part.byteOffset} ${part.length} ${bytes.slice(-2).join()} ${bytes.at(-1)} ${bytes[9]}`);
  bytes.set([9, 8], 3);
  bytes.copyWithin(0, 3);
  lines.push(`${bytes.join()} ${bytes.toSorted().join()} ${bytes.indexOf(8)} ${bytes.includes(7)} ${bytes.reduce((sum, byte) => sum + byte, 0)}`);
  lines.push(new Float64Array([3, NaN, -0, 0, -1]).sort().join(), new Uint8Array([10, 9, 1]).sort().join(), new Int8Array([1, 2, 3]).fill(7, 1).reverse().join());
  const view = new DataView(new ArrayBuffer(16));
  view.setInt16(0, -2);
  view.setUint32(2, 0xdeadbeef, true);
  view.setFloat64(8, Math.PI);
  lines.push(new Uint8Array(view.buffer).join(), `${view.getUint16(0)} ${view.getInt32(2)} ${view.getFloat32(8)} ${view.getFloat64(8)}`);
  try {
    view.getInt32(13);
  } catch (error) {
    lines.push(error instanceof RangeError ? error.name : "another error");
  }
  return lines.join("\n");
}

console.log(run());
