// `Bytes` (024 T001): what makes one, its parts and its searches.
import { Bytes, constantTimeEquals } from "rt:bytes";
import { i64, u8 } from "rt:num";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function thrown(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return error instanceof RangeError || error instanceof TypeError ? `${error.name} ${error.code}` : "other";
  }
}

function makes(): void {
  show("text", Bytes.from("añ€😀").toHex());
  show("lone", Bytes.from("a\ud800b").toHex());
  show("list", Bytes.from([u8(1), u8(255)]).toHex());
  const array = new Uint8Array([1, 2, 3, 4, 5]);
  const copy = Bytes.from(array.subarray(1, 4));
  const buffer = Bytes.from(array.buffer);
  array[2] = 9;
  show("copy", copy.toHex());
  show("buffer", buffer.toHex());
  show("empty", `${Bytes.empty().length} [${Bytes.empty().toHex()}] ${Bytes.from("").length}`);
  show("concat", Bytes.concat([copy, Bytes.empty(), buffer.slice(3)]).toHex());
  show("concat none", Bytes.concat([]).length);
}

function parts(): void {
  const bytes = Bytes.from("hello world");
  show("length", bytes.length);
  show("at", `${bytes.at(0)} ${bytes.at(10)}`);
  show("at end", thrown(() => bytes.at(11)));
  show("at below", thrown(() => bytes.at(-1)));
  show("at part", thrown(() => bytes.slice(0, 3).at(3)));
  show("slice", bytes.slice(6).toText());
  show("slice both", bytes.slice(2, 5).toText());
  show("slice negative", bytes.slice(-5, -1).toText());
  const past = [bytes.slice(20), bytes.slice(-99, 99), bytes.slice(5, 2)];
  show("slice past", past.map((part) => `[${part.toText()}]`).join(" "));
  show("slice of slice", bytes.slice(3, 9).slice(1, 3).toHex());
  show("slice all", bytes.slice().equals(bytes));
}

function order(): void {
  const [a, b] = [Bytes.from("abc"), Bytes.from("abd")];
  show("equals", `${a.equals(Bytes.from("abc"))} ${a.equals(b)} ${a.equals(a.slice(0, 2))}`);
  show("compare", `${a.compare(b)} ${b.compare(a)} ${a.compare(a)} ${a.compare(a.slice(0, 2))}`);
  show("compare high", Bytes.from([u8(200)]).compare(Bytes.from([u8(100)])));
  show("starts", `${a.startsWith(Bytes.from("ab"))} ${a.startsWith(b)} ${a.startsWith(Bytes.from("abcd"))}`);
  show("ends", `${a.endsWith(Bytes.from("bc"))} ${a.endsWith(b)} ${a.endsWith(Bytes.from("zabc"))}`);
  show("ends empty", `${a.startsWith(Bytes.empty())} ${a.endsWith(Bytes.empty())}`);
  show("constant", `${constantTimeEquals(a, Bytes.from("abc"))} ${constantTimeEquals(a, b)}`);
  const array = new Uint8Array([0, 97, 98, 99]);
  show("constant array", `${constantTimeEquals(a, array.subarray(1))} ${constantTimeEquals(array, a)}`);
}

function searches(): void {
  const text = Bytes.from("one, two, three, two").slice(5);
  const two = Bytes.from("two");
  show("index", `${text.indexOf(two)} ${text.indexOf(two, 1)} ${text.indexOf(two, 13)}`);
  show("index none", `${text.indexOf(Bytes.from("one"))} ${text.indexOf(Bytes.from("three, two!"))}`);
  show("index byte", `${text.indexOf(u8(44))} ${text.indexOf(u8(44), 4)} ${text.indexOf(u8(33))}`);
  show("index negative", text.indexOf(two, -3));
  const none = Bytes.empty();
  show("index empty", `${text.indexOf(none)} ${text.indexOf(none, 4)} ${text.indexOf(none, 99)}`);
  const joined = (pieces: Bytes[]): string => pieces.map((piece) => piece.toText()).join("|");
  show("split", joined(text.split(Bytes.from(", "))));
  show("split byte", joined(text.split(u8(116))));
  show("split none", joined(two.split(u8(33))));
  show("split empty", joined(two.split(none)));
  show("split nothing", none.split(u8(33)).length);
  show("split nothing by nothing", none.split(none).length);
}

function outputs(): void {
  const bytes = Bytes.from([u8(251), u8(239), u8(255), u8(1)]);
  show("hex", bytes.toHex());
  show("base64", `${bytes.toBase64()} ${bytes.toBase64(true)}`);
  show("text", Bytes.from([u8(97), u8(255), u8(98)]).toText());
  show("fatal", thrown(() => bytes.toText(true)));
  show("fatal good", Bytes.from("añ").toText(true));
  const copy = bytes.slice(1).toUint8Array();
  copy[0] = 7;
  show("array", `${copy.join()} ${bytes.at(1)}`);
  const view = bytes.slice(1, 3).asUint8Array();
  show("view", `${view.length} ${view[0]} ${view[1]} ${view[2]} ${view.byteOffset}`);
  show("lengths", i64(3) === bytes.slice(1).length);
}

export function run(): string {
  makes();
  parts();
  order();
  searches();
  outputs();
  return lines.join("\n");
}
