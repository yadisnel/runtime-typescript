// `DataView`: each getter and setter in both byte orders, and its limits.
const lines: string[] = [];

function kind(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? "RangeError" : error instanceof TypeError ? "TypeError" : "other";
  }
}

function reads(): void {
  const bytes = new Uint8Array([0x81, 0x02, 0xc3, 0x04, 0x85, 0x06, 0x47, 0xf8, 0x09]);
  const view = new DataView(bytes.buffer);
  lines.push(`${view.getInt8(0)} ${view.getUint8(0)}`);
  for (const little of [true, false]) {
    lines.push(`${view.getInt16(0, little)} ${view.getUint16(0, little)} ${view.getInt32(0, little)} ${view.getUint32(0, little)}`);
    lines.push(`${view.getFloat16(1, little)} ${view.getFloat32(1, little)} ${view.getFloat64(1, little)}`);
    lines.push(`${view.getBigInt64(0, little)} ${view.getBigUint64(0, little)} ${view.getBigInt64(1, little)}`);
  }
  lines.push(`${view.getUint16(0) === view.getUint16(0, false)}`);
}

function writes(): void {
  const bytes = new Uint8Array(8);
  const view = new DataView(bytes.buffer);
  const show = (action: () => void): void => {
    bytes.fill(0);
    action();
    lines.push(`${bytes}`);
  };
  show(() => view.setInt8(1, -2));
  show(() => view.setUint8(1, 257));
  for (const little of [true, false]) {
    show(() => view.setInt16(1, -2, little));
    show(() => view.setUint16(1, 65537, little));
    show(() => view.setInt32(1, -3, little));
    show(() => view.setUint32(1, 4294967298, little));
    show(() => view.setFloat16(1, 1.5, little));
    show(() => view.setFloat32(1, 0.1, little));
    show(() => view.setFloat64(0, 0.1, little));
    show(() => view.setBigInt64(0, -2n, little));
    show(() => view.setBigUint64(0, 18446744073709551618n, little));
  }
}

function limits(): void {
  const buffer = new ArrayBuffer(8, { maxByteLength: 16 });
  const whole = new DataView(buffer, 2);
  const part = new DataView(buffer, 2, 4);
  lines.push(`${whole.byteOffset} ${whole.byteLength} ${part.byteLength} ${whole.buffer === buffer}`);
  lines.push(kind(() => part.getInt32(1)), kind(() => part.getInt8(-1)), kind(() => part.setInt8(4, 1)));
  lines.push(kind(() => part.getInt8(Infinity)), kind(() => part.getInt8(3.9)), kind(() => part.getFloat64(0)));
  lines.push(kind(() => new DataView(buffer, 9)), kind(() => new DataView(buffer, 1, 8)), kind(() => new DataView(buffer, -1)));
  buffer.resize(16);
  lines.push(`${whole.byteLength} ${part.byteLength}`);
  buffer.resize(4);
  lines.push(`${whole.byteLength} ${kind(() => part.byteLength)} ${kind(() => part.byteOffset)} ${kind(() => part.getInt8(0))}`);
  buffer.resize(1);
  lines.push(`${kind(() => whole.byteLength)} ${kind(() => whole.getInt8(0))}`);
}

export function run(): string {
  lines.length = 0;
  reads();
  writes();
  limits();
  return lines.join("\n");
}
