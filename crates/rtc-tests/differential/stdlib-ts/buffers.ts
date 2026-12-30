// The bytes of `rt:bytes`: places, searches, texts and a buffer that grows. A byte is not read alone, since `at` has no stand-in.
import { Bytes, BytesMut, constantTimeEquals } from "rt:bytes";

function problem(work: () => unknown): string {
  try {
    return String(work());
  } catch (error) {
    return error instanceof Error ? error.name : "another error";
  }
}

function fixed(): string[] {
  const text = Bytes.from("one, two, ñandú 😀");
  const [comma, two] = [Bytes.from(", "), Bytes.from("two")];
  const part = text.slice(5, 8);
  const parts = text.split(comma).map((piece) => `<${piece.toText()}>`);
  return [
    `${text.length} ${text.toHex()}`,
    `${text.toBase64()} ${Bytes.from([251, 255, 254]).toBase64(true)} ${Bytes.from([251, 255]).toBase64()}`,
    `${part.toText()} ${part.equals(two)} ${part.compare(two)} ${part.compare(comma)} ${comma.compare(part)}`,
    `${text.indexOf(comma)} ${text.indexOf(comma, 4)} ${text.indexOf(44, 9)} ${text.indexOf(Bytes.from("no"))}`,
    `${text.startsWith(Bytes.from("one"))} ${text.endsWith(two)} ${text.endsWith(Bytes.empty())}`,
    `${parts.join("")} ${text.split(32).length}`,
    `${Bytes.concat([part, comma, part]).toText()} ${Bytes.concat([]).length}`,
    `${constantTimeEquals(part, two)} ${constantTimeEquals(part, new Uint8Array([1, 2, 3]))}`,
    `${problem(() => text.at(99))} ${problem(() => text.slice(3, 99).length)}`,
    `${Bytes.from([97, 255, 98]).toText()} ${problem(() => Bytes.from([97, 255]).toText(true))}`,
  ];
}

function growing(): string[] {
  const buffer = new BytesMut(2);
  buffer.append("abcde");
  buffer.append("ñ");
  buffer.append(new Uint8Array([33, 34]));
  buffer.append(Bytes.from("end"));
  const first = buffer.splitTo(3);
  const rest = buffer.length;
  buffer.truncate(4);
  const frozen = buffer.freeze();
  return [`${first.toText()} ${rest} ${frozen.toText()} ${frozen.length}`, `${problem(() => new BytesMut(1).set(0, 1))} ${buffer.length}`];
}

export function run(): string {
  const source = new Uint8Array([1, 2, 3]);
  const copy = Bytes.from(source);
  const given = copy.toUint8Array();
  given[0] = 9;
  source[1] = 9;
  return [...fixed(), ...growing(), `${copy.toHex()} ${given.join()}`].join("\n");
}

console.log(run());
