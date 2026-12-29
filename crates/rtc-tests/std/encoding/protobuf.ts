// Protocol Buffers (027 FR-005): the bytes of its encoding guide, the defaults of proto3 and the unknown fields.

import { Bytes } from "rt:bytes";
import { hex, protobuf } from "rt:encoding";
import { i64 as toI64, u64 as toU64 } from "rt:num";
import { ValidationError } from "rt:validate";

const NUMBERS = `syntax = "proto3";
message Numbers {
  int32 a = 1; int64 b = 2; uint32 c = 3; uint64 d = 4; sint32 e = 5; sint64 f = 6; fixed32 g = 7;
  fixed64 h = 8; sfixed32 i = 9; sfixed64 j = 10; float k = 11; double l = 12; bool m = 13;
}`;

interface Numbers {
  a: i32;
  b: i64;
  c: u32;
  d: u64;
  e: i32;
  f: i64;
  g: u32;
  h: u64;
  i: i32;
  j: i64;
  k: f32;
  l: number;
  m: boolean;
}

interface Line {
  name: string;
  unitPrice: i64;
}

interface Order {
  id: number;
  note?: string;
  lines: Line[];
  rates: number[];
  codes: u32[];
  byName: [string, Line][];
  card?: string;
  cash?: Line;
  state: i32;
  parent?: Order;
  data: Bytes;
}

const orders = protobuf.schema<Order>(`syntax = "proto3";
package shop.v1;
enum State { STATE_UNKNOWN = 0; STATE_PAID = 1; }
message Order {
  message Line { string name = 1; sint64 unit_price = 2; }
  int32 id = 1;
  optional string note = 2;
  repeated Line lines = 3;
  repeated double rates = 4;
  repeated uint32 codes = 5 [packed = false];
  map<string, Line> by_name = 6;
  oneof payment { string card = 7; Line cash = 8; }
  State state = 9;
  Order parent = 10;
  bytes data = 11;
}`);
const numbers = protobuf.schema<Numbers>(NUMBERS);

function written(message: Order): string {
  return protobuf.encode(orders, message).toHex();
}

function read(text: string): Order {
  return protobuf.decode(orders, hex.decode(text));
}

function told({ id, note, lines, rates, codes, byName, card, cash, state, parent, data }: Order): string {
  const line = ({ name, unitPrice }: Line): string => `${name}=${unitPrice}`;
  const lists = `[${lines.map(line)}] [${rates}] [${codes}] [${byName.map(([key, value]) => `${key}:${line(value)}`)}]`;
  const one = `${card} ${cash === undefined ? "none" : line(cash)}`;
  return `${id} ${note} ${lists} ${one} ${state} ${data.toHex()}${parent === undefined ? "" : ` (${told(parent)})`}`;
}

function refused(run: () => unknown): void {
  try {
    run();
    console.log("accepted");
  } catch (error) {
    if (error instanceof ValidationError) {
      console.log(error.issues.map(({ path, code }) => `${path} ${code}`).join(", "));
    } else if (error instanceof SyntaxError || error instanceof TypeError) {
      console.log(`${error.name} ${error.code}: ${error.message}`);
    } else {
      console.log("another error");
    }
  }
}

const empty: Order = { id: 0, lines: [], rates: [], codes: [], byName: [], state: 0, data: Bytes.empty() };
console.log(`"${written(empty)}"`, told(read("")));
console.log(written({ ...empty, id: 150 }), written({ ...empty, id: -1 }), written({ ...empty, note: "" }));
const whole: Order = {
  id: 1,
  note: "testing",
  lines: [{ name: "a", unitPrice: -2 }, { name: "", unitPrice: 0 }],
  rates: [1, 0.5],
  codes: [3, 270],
  byName: [["x", { name: "y", unitPrice: 1 }]],
  cash: { name: "", unitPrice: 0 },
  state: 7,
  parent: { ...empty, id: 2 },
  data: hex.decode("ff00"),
};
console.log(written(whole));
console.log(told(read(written(whole))));

const widest: Numbers = {
  a: -2147483648,
  b: toI64("-9223372036854775808"),
  c: 4294967295,
  d: toU64("18446744073709551615"),
  e: -2147483648,
  f: toI64("-9223372036854775808"),
  g: 4294967295,
  h: toU64("18446744073709551615"),
  i: -2147483648,
  j: toI64("-9223372036854775808"),
  k: 0.5,
  l: -0,
  m: true,
};
const bytes = protobuf.encode(numbers, widest);
const { a, b, c, d, e, f, g, h, i, j, k, l, m } = protobuf.decode(numbers, bytes);
console.log(bytes.toHex());
console.log(`${a} ${b} ${c} ${d} ${e} ${f} ${g} ${h} ${i} ${j} ${k} ${Object.is(l, -0)} ${m}`);

// Lists in both forms, the last value of a field, a message in two pieces, and the last member of a `oneof`.
console.log(told(read("2a048e029e032806")), told(read("0801080221000000000000f03f")));
console.log(told(read("42030a016142021004")), told(read("42030a01613a0162")));
console.log(told(read("320a0a0178120510020a0161320512030a0162320a0a017812050a01631004")));

// The unknown fields of a message and of those inside it go where their object goes.
const known = read("a206016b0801a3060801a406".concat("1a060a0161d80601", "5204a2060178", "320b0a01781206f80602", "0a0179"));
console.log(told(known), written(known));
console.log(written({ ...empty, lines: known.lines }), written({ ...known }));

for (const text of ["08", "00", "0f", "0c", "0b0801", "0b14", "5205", "12", "1202ff00", "1201ff", "08ffffffffffffffffffff01"]) {
  refused(() => read(text));
}
refused(() => read("5202".repeat(1).concat("52")));
refused(() => written({ ...empty, card: "a", cash: { name: "", unitPrice: 0 } }));
refused(() => written({ ...empty, id: 1.5 }));
refused(() => written({ ...empty, id: 2147483648 }));

export function run(): string {
  return "";
}
