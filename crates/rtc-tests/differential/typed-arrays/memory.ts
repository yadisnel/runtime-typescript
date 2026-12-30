// Views over one buffer: `DataView` in both orders, copies that overlap, and buffers that change their size.

function told(work: () => unknown): string {
  try {
    return String(work());
  } catch (error) {
    return error instanceof Error ? error.name : "no error";
  }
}

export function run(): string {
  const buffer = new ArrayBuffer(16);
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer, 2, 12);
  const lines: string[] = [];
  view.setInt16(0, -2);
  view.setInt16(2, -2, true);
  view.setFloat32(4, 1.1);
  view.setBigUint64(4, 2n ** 64n - 2n, true);
  lines.push(bytes.join(), `${view.getUint16(0)} ${view.getUint16(2, true)} ${view.getFloat64(4)} ${view.getBigInt64(4, true)}`);
  view.setFloat64(0, Math.PI, true);
  lines.push(bytes.join(), `${view.getFloat64(0, true)} ${view.byteOffset} ${view.byteLength}`);
  lines.push(told(() => view.getInt32(9)), told(() => view.setUint8(12, 1)), told(() => new Uint32Array(buffer, 2)));

  const numbers = Uint8Array.of(1, 2, 3, 4, 5, 6);
  numbers.set(numbers.subarray(0, 4), 2);
  lines.push(numbers.join());
  numbers.copyWithin(0, 1, 4);
  lines.push(numbers.join(), told(() => numbers.set([1, 2], 5)));

  const clamped = Uint8ClampedArray.from([-1, 0.5, 1.5, 2.5, 254.5, 300, Number.NaN]);
  const wrapped = Int8Array.from([-129, 128, 255.9, -0.9, Number.POSITIVE_INFINITY]);
  lines.push(clamped.join(), wrapped.join(), Float32Array.of(0.1, 16777217, 1e39).join());

  const floats = new Float64Array([3, -0, Number.NaN, 0, -1]);
  lines.push(floats.toSorted().join(), `${Object.is(floats.toSorted()[1], -0)} ${floats.indexOf(Number.NaN)} ${floats.includes(Number.NaN)}`);
  lines.push(floats.with(0, 9).toReversed().join(), told(() => floats.with(5, 1)), `${floats.at(-1)} ${floats.findLastIndex((one) => one === 0)}`);

  const growing = new ArrayBuffer(2, { maxByteLength: 6 });
  const tracked = new Uint8Array(growing);
  growing.resize(5);
  tracked[4] = 7;
  lines.push(`${tracked.length} ${tracked.join()} ${growing.resizable} ${told(() => growing.resize(7))}`);
  const moved = growing.transfer(3);
  lines.push(`${growing.detached} ${growing.byteLength} ${tracked.length} ${moved.byteLength}`);
  lines.push(new Uint16Array(new Uint8Array([1, 255])).join(), String(new Uint8Array(buffer.slice(-3)).length));
  return lines.join("\n");
}

console.log(run());
