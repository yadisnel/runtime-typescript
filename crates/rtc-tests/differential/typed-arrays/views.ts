// The conversions of each class of elements, views of one buffer, the order of the bytes and the members.

function hex(buffer: ArrayBuffer): string {
  return Array.from(new Uint8Array(buffer), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

export function run(): string {
  const values = [0, -1, 1.7, 255, 256, 65537, 2147483648, -2147483649, NaN, Infinity, 0.5, 1.5, 2.5];
  const lines = [
    new Uint8Array(values).join(),
    new Int8Array(values).join(),
    new Uint8ClampedArray(values).join(),
    new Uint16Array(values).join(),
    new Int16Array(values).join(),
    new Uint32Array(values).join(),
    new Int32Array(values).join(),
    new Float32Array([...values, 0.1, 1e40]).join(),
    new Float64Array(values).join(),
    new BigInt64Array([-1n, 2n ** 63n]).join(),
    new BigUint64Array([-1n, 2n ** 64n]).join(),
  ];
  const buffer = new ArrayBuffer(16);
  const [bytes, words] = [new Uint8Array(buffer), new Uint32Array(buffer, 4, 2)];
  words.set([0x01020304, 0xfffefdfc]);
  bytes[0] = 300;
  bytes.subarray(12).fill(7);
  lines.push(hex(buffer), `${words.byteOffset} ${words.byteLength} ${words.length} ${bytes.subarray(-4, -2).join()}`);
  const view = new DataView(buffer);
  view.setInt16(0, -2);
  view.setFloat32(4, 1.5, true);
  view.setFloat64(8, Math.PI);
  view.setBigInt64(8, view.getBigInt64(8) + 1n);
  lines.push(hex(buffer), `${view.getUint16(0, true)} ${view.getFloat32(4)} ${view.getFloat64(8)} ${view.getInt8(1)}`);
  const list = Int16Array.from([5, -3, 9, 1]);
  lines.push(list.toSorted().join(), list.toReversed().join(), list.map((x) => x * 20000).join(), list.with(0, 1).join());
  lines.push(`${list.indexOf(9)} ${list.includes(4)} ${list.at(-1)} ${list.findLast((x) => x < 0)}`);
  lines.push(hex(buffer.slice(2, 6)), list.copyWithin(0, 2).join(), [...list.entries()].join(";"), list.slice(1, 3).join());
  try {
    lines.push(String(new Uint32Array(buffer, 2).length));
  } catch (error) {
    lines.push(error instanceof RangeError ? "RangeError" : "another");
  }
  return lines.join("\n");
}

console.log(run());
