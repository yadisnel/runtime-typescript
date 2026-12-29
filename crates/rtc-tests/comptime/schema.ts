// The build reads a `.proto` file, and the program has the fields of its message (027 FR-005).
import { readText } from "rt:comptime";
import { hex, protobuf } from "rt:encoding";
import { i64 } from "rt:num";

interface Line { name: string; unitPrice: number }
interface Order { id: i64; lines: Line[]; note?: string }

const text = comptime(() => readText("shop.proto"));
const orders = protobuf.schema<Order>(text);

function inside(): string {
  const local = comptime(() => readText("shop.proto"));
  const again = protobuf.schema<Order>(local);
  const direct = protobuf.schema<Order>(comptime(() => readText("shop.proto")));
  const bytes = protobuf.encode(again, { id: i64("9007199254740993"), lines: [], note: "n" });
  return `${hex.encode(bytes)} ${protobuf.decode(direct, bytes).id}`;
}

export function run(): string {
  const bytes = protobuf.encode(orders, { id: 7, lines: [{ name: "tea", unitPrice: 2.5 }] });
  const read = protobuf.decode(orders, bytes);
  const lines = read.lines.map((line) => `${line.name} ${line.unitPrice}`);
  return `${hex.encode(bytes)} ${read.id} ${lines.join()} ${read.note} ${inside()}`;
}
