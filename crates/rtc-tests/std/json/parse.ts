// Values read as their types, and written again as `JSON.stringify` writes them (026 FR-002, FR-005).
import { Bytes } from "rt:bytes";
import { json } from "rt:json";
import type { decimal } from "rt:num";

const lines: string[] = [];

function print(...values: unknown[]): void {
  lines.push(values.map((value) => String(value)).join(" "));
}

interface Leaf {
  value: f64;
  next?: Leaf;
}

interface Order {
  id: i64;
  customer: { name: string; email?: string };
  lines: { sku: string; count: u8 }[];
  note: string | null;
  tags: (string | f64)[];
  place: [f64, f64];
  extra: unknown;
  chain: Leaf;
}

const text = `{
  "id": 9007199254740993, "unknown": {"deep": [1, 2]},
  "customer": {"name": "Jos\\u00e9 \\ud83d\\ude00"},
  "lines": [{"sku": "a", "count": 2}, {"count": 3, "sku": "b"}],
  "note": null, "tags": ["x", 1.5], "place": [1, -2],
  "extra": {"b": [true, null], "a": "z"},
  "chain": {"value": 1, "next": {"value": 2}}
}`;
const order = json.parse<Order>(text);
print(`${order.id}`, order.customer.name, order.customer.email, "email" in order.customer);
print(order.lines.map(({ sku, count }) => `${sku}${count}`).join(), order.note, order.tags.length);
print(order.place[1], order.chain.next?.value, order.chain.next?.next);
print(JSON.stringify(order));
print(json.stringify(order) === JSON.stringify(order));
print(json.stringify(order.extra, { sortKeys: true }));
print(json.stringify({ b: [1, { d: 1, c: [] }], a: {} }, { indent: 2, sortKeys: true }));
print(json.stringify([1, [2]], { indent: "--" }) === JSON.stringify([1, [2]], null, "--"));
print(json.stringify([1], { indent: 20 }) === JSON.stringify([1], null, 20));

const price: decimal = json.parse<decimal>('"10.50"');
print(json.stringify({ price }));
print(json.stringifyBytes({ name: "é" }).toHex());
print(json.parse<{ name: string }>(Bytes.from('{"name":"é"}')).name);
try {
  json.parse<string>(Bytes.from([0x22, 0xff, 0x22]));
} catch (error) {
  print(error instanceof SyntaxError ? error.code : "another");
}
print(json.parse<boolean[]>(" [ true , false ] ").join(), JSON.stringify(json.parse<{ a?: i32 }>("{}")));

export function run(): string {
  return lines.join("\n");
}
