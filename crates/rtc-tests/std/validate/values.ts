import { validate } from "rt:validate";

// What `validate` gives for a value that is right (048 FR-001, FR-002).

enum Color {
  Red = "red",
  Blue = "blue",
}

interface Tree {
  value: i32;
  children: Tree[];
}

type Shape = { kind: "circle"; radius: number } | { kind: "square"; side: i32 };

interface All {
  text: string;
  flag: boolean;
  nothing: null;
  half: number;
  int: i32;
  big: i64;
  small: u8;
  color: Color;
  pair: [string, i32];
  list: number[];
  either: string | number;
  maybe?: string;
  other?: string | undefined;
  any: unknown;
  shapes: Shape[];
  a_b: { "c/d": string };
}

const TEXT = `{
  "text": "t", "flag": true, "nothing": null, "half": 0.5, "int": -3, "big": 9007199254740991, "small": 255,
  "color": "blue", "pair": ["p", 7], "list": [1, 2.5], "either": 4, "any": {"x": [1]}, "extra": 1,
  "shapes": [{"kind": "square", "side": 2}, {"kind": "circle", "radius": 1.5}], "a_b": {"c/d": "e"}
}`;

function area(shape: Shape): number {
  return shape.kind === "circle" ? shape.radius * 2 : shape.side * shape.side;
}

function total(tree: Tree): i32 {
  let sum = tree.value;
  for (const child of tree.children) {
    sum += total(child);
  }
  return sum;
}

export function run(): string {
  const all = validate<All>(JSON.parse(TEXT));
  const lines = [`${all.text} ${all.flag} ${all.nothing} ${all.half}`, `${all.int + 1} ${all.big} ${all.small}`];
  lines.push(`${all.color === Color.Blue} ${all.pair[0]}${all.pair[1]} ${all.list.join(",")} ${all.either}`);
  lines.push(`${"maybe" in all} ${"extra" in all} ${JSON.stringify(all.any)} ${all.shapes.map(area).join(",")}`);
  lines.push(all.a_b["c/d"]);
  lines.push(JSON.stringify(all));
  const tree = validate<Tree>(JSON.parse('{"value":1,"children":[{"value":2,"children":[]},{"value":3,"children":[]}]}'));
  lines.push(`${total(tree)}`);
  lines.push(`${validate<string>("s")} ${validate<number>(1)} ${validate<string | null>(null)} ${validate<3 | 4>(4)}`);
  const made = { value: 5, children: [] };
  lines.push(`${validate<{ value: number }>(made).value}`);
  lines.push(validate<string[]>(["a", "b"]).concat("c").join(""));
  return lines.join("\n");
}
