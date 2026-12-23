// The bytes that `Bytes.view` and `asUint8Array` share (024 FR-002): a development build throws at a write, and every
// build at what would leave the `Bytes` without its bytes.
import { Bytes, BytesMut } from "rt:bytes";

const lines: string[] = [];

/** What `write` throws, or nothing. */
function tried(name: string, write: () => void): void {
  let result = "written";
  try {
    write();
  } catch (error) {
    result = error instanceof TypeError ? `TypeError ${error.code}` : "another error";
  }
  lines.push(`${name}: ${result}`);
}

export function run(): string {
  const source = new Uint8Array([3, 1, 2, 5, 4, 0, 0, 0]);
  const other = new Uint8Array(source.buffer, 4);
  source[0] = 7;
  const seen = Bytes.view(source);
  lines.push(`seen: ${seen.toHex()}`);
  tried("element", () => {
    source[0] = 1;
  });
  tried("another view", () => {
    other[0] = 9;
  });
  tried("fill", () => {
    source.fill(6, 1, 2);
  });
  tried("set", () => {
    source.set([8], 2);
  });
  tried("sort", () => {
    source.subarray(3, 5).sort();
  });
  tried("data view", () => {
    new DataView(source.buffer).setUint16(6, 0x0102);
  });
  tried("outside", () => {
    source[20] = 1;
  });
  lines.push(`after: ${seen.toHex()}`);
  tried("transfer", () => {
    source.buffer.transfer();
  });
  lines.push(`kept: ${seen.length} ${source.length}`);

  const room = new ArrayBuffer(4, { maxByteLength: 8 });
  const whole = Bytes.view(new Uint8Array(room));
  tried("resize", () => {
    room.resize(2);
  });
  lines.push(`room: ${whole.toHex()} ${room.byteLength}`);

  const copy = Bytes.from(source);
  const array = new Uint8Array(copy.asUint8Array().buffer);
  tried("as array", () => {
    array[0] = 255;
  });
  tried("a copy", () => {
    copy.toUint8Array()[0] = 255;
  });
  const buffer = new BytesMut(8);
  buffer.append("abcd");
  const head = buffer.splitTo(2).asUint8Array();
  buffer.append("e");
  lines.push(`own writes: ${buffer.freeze().toText()} ${head.length}`);
  return lines.join("\n");
}
