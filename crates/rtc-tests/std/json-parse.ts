import { parse, parse$2 } from "./rt:lang/json.ts";

interface Named {
  name: unknown;
  note?: string | undefined;
}

/** The value as text, with the names of its keys in their order. */
function shown(value: unknown): string {
  if (typeof value === "string") {
    return `"${value}"`;
  }
  if (Array.isArray(value)) {
    const items: string[] = [];
    for (let index = 0; index < value.length; index += 1) {
      items.push(shown(value[index]));
    }
    return `[${items.join(", ")}]`;
  }
  if (typeof value === "object" && value !== null) {
    const pairs = Object.entries(value).map(([key, item]) => `${key}: ${shown(item)}`);
    return `{${pairs.join(", ")}}`;
  }
  if (typeof value === "number" || typeof value === "boolean" || value === null || value === undefined) {
    return `${value}`;
  }
  return typeof value;
}

function total(text: string): number {
  const data = parse(text);
  if (typeof data !== "object" || data === null || !("items" in data)) {
    return -1;
  }
  const items = data.items;
  if (!Array.isArray(items)) {
    return -2;
  }
  let sum = 0;
  for (const item of items) {
    if (typeof item === "object" && item !== null && "price" in item && typeof item.price === "number") {
      sum += item.price;
    }
  }
  return sum;
}

function named(text: string): string {
  const value = parse(text);
  if (typeof value !== "object" || value === null || !("name" in value)) {
    return "no name";
  }
  const seen: Named = value;
  try {
    return `${shown(seen.name)} ${seen.note === undefined ? "without a note" : seen.note}`;
  } catch (error) {
    return error instanceof TypeError ? "TypeError" : "another error";
  }
}

export function run(): string {
  const lines: string[] = [];
  const texts = [
    "null", "true", " false ", "0", "-0.5e3", "1E400", "\"\"", "[]", "{}", "[[], {}, [[1]]]",
    '{"b": 1, "a": 2, "1": 3, "0": 4, "b": 5}', '{"list": [1, 2.5, "three", null, true], "deep": {"x": {"y": []}}}',
    '"\\u00e9\\n\\ud83d\\ude00\\/"', '{"__proto__": 1, "length": 2, "toString": 3}',
  ];
  for (const text of texts) {
    lines.push(shown(parse(text)));
  }
  lines.push(`${total('{"items":[{"price":2},{"price":3.5},{"name":"free"},7,null]}')}`);
  lines.push(`${total('{"items":"none"}')} ${total("[1,2]")} ${total("3")}`);
  lines.push(named('{"name": "a"}'), named('{"name": [1], "note": "b"}'), named('{"note": "b"}'));

  for (const text of ["", "{", "[1,]", "01", '"\t"', "nul", "1 1", "{'a':1}", '{"a"}', "[1", "\u00a01"]) {
    try {
      parse(text);
      lines.push("accepted");
    } catch (error) {
      lines.push(error instanceof SyntaxError ? error.name : "another error");
    }
  }

  const read = parse('{"a": 1, "list": [10, 20]}');
  if (typeof read === "object" && read !== null) {
    const keys = ["a", "b", "list", "toString", "0"];
    lines.push(keys.map((key) => `${key in read}`).join(" "));
    lines.push(Object.keys(read).join(), `${"a" in read} ${"z" in read} ${"valueOf" in read}`);
    if ("list" in read && "a" in read && Array.isArray(read.list)) {
      read.list.push("new");
      read.a = [read.a];
      const at = ["0", "2", "3", "00", "-1", "length", "map", "nothing"];
      const { list } = read;
      if (Array.isArray(list)) {
        lines.push(at.map((key) => `${key in list}`).join(" "), `${list.length} ${1 in list} ${7 in list}`);
      }
    }
  }
  lines.push(shown(read));

  const order: string[] = [];
  const revived = parse$2('{"a": [1, "x", {"b": 2}], "gone": 1, "c": {"d": null}}', (key, value) => {
    order.push(key);
    if (key === "gone" || value === "x") {
      return undefined;
    }
    return typeof value === "number" ? value * 2 : value;
  });
  lines.push(order.join(), shown(revived), shown(parse$2("[1]", undefined)));
  lines.push(shown(parse$2("7", (key, value) => [key, value])));
  return lines.join("\n");
}
