// `BytesMut` (024 T001): what grows, what is cut and what the frozen parts keep.
import { Bytes, BytesMut } from "rt:bytes";
import { u8 } from "rt:num";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function thrown(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError ? `${error.name} ${error.code}` : "other";
  }
}

function grows(): void {
  const buffer = new BytesMut();
  show("new", `${buffer.length} ${buffer.capacity}`);
  for (let at = 0; at < 200; at += 1) {
    buffer.push(u8(at));
  }
  show("pushed", `${buffer.length} ${buffer.capacity >= buffer.length}`);
  buffer.append("ñ\udc00");
  buffer.append(Bytes.from("xy"));
  buffer.append(new Uint8Array([1, 2, 3]).subarray(1));
  show("appended", buffer.freeze().slice(198).toHex());
  const sized = new BytesMut(10);
  sized.append("0123456789");
  show("sized", sized.capacity);
  sized.reserve(0);
  show("reserve none", sized.capacity);
  sized.reserve(5);
  show("reserve", `${sized.capacity} ${sized.length}`);
}

function changes(): void {
  const buffer = new BytesMut(8);
  buffer.append("abcdef");
  buffer.set(1, u8(66));
  buffer.truncate(20);
  show("cut beyond", buffer.length);
  buffer.truncate(4);
  show("cut", buffer.length);
  buffer.push(u8(33));
  show("set", buffer.freeze().toText());
  show("frozen", `${buffer.length} ${buffer.capacity} ${buffer.freeze().length}`);
  buffer.append("again");
  buffer.clear();
  show("clear", `${buffer.length} ${buffer.capacity > 0}`);
}

function shares(): void {
  const buffer = new BytesMut(16);
  buffer.append("headbody");
  const head = buffer.splitTo(4);
  show("split", `${head.toText()} ${buffer.length} ${buffer.capacity}`);
  buffer.set(0, u8(66));
  buffer.append(" and a tail that needs more room");
  buffer.set(0, u8(98));
  show("head kept", head.toText());
  const rest = buffer.splitTo(buffer.length);
  show("rest", rest.toText());
  show("empty", `${buffer.length} ${buffer.splitTo(0).length}`);
  buffer.append("new");
  show("after", `${rest.slice(0, 4).toText()} ${buffer.freeze().toText()}`);
  const own = new BytesMut();
  own.append("ab");
  const first = own.freeze();
  own.append(first);
  own.append(first);
  show("own", `${own.freeze().toText()} ${first.toText()}`);
}

function limits(): void {
  const buffer = new BytesMut(4);
  buffer.append("ab");
  show("set end", thrown(() => buffer.set(2, u8(0))));
  show("set below", thrown(() => buffer.set(-1, u8(0))));
  show("split beyond", thrown(() => buffer.splitTo(3)));
  show("split below", thrown(() => buffer.splitTo(-1)));
  show("reserve below", thrown(() => buffer.reserve(-1)));
  show("reserve beyond", thrown(() => buffer.reserve(281474976710655)));
  show("cut below", thrown(() => buffer.truncate(-1)));
  show("capacity below", thrown(() => new BytesMut(-1)));
  show("capacity beyond", thrown(() => new BytesMut(281474976710657)));
  show("kept", buffer.freeze().toText());
}

export function run(): string {
  grows();
  changes();
  shares();
  limits();
  return lines.join("\n");
}
