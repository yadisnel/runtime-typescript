import { format, formatTo, StringBuilder } from "rt:text";

class Point {
  constructor(readonly x: number, readonly y: number) {}

  toString(): string {
    return `(${this.x}, ${this.y})`;
  }
}

function thrown(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof SyntaxError ? `${error.code}: ${error.message}` : "another error";
  }
}

/** Not a literal, so that the template is read when it runs. */
function shown(templates: readonly string[], value: number): string {
  return templates.map((template) => `[${format(template, value)}]`).join(" ");
}

function lists(): string {
  const points = [new Point(1, 2), new Point(3, 4)];
  const pieces = [
    format("{} {} {} {}", [1, 2], [], [[1], [2, 3]], points),
    format("{:?} {:?} {:?}", [1, "a"], [], { rows: [[1], []] }),
    format(["{", "} {:", "?}"].join(""), points, [["x"], []]),
  ];
  return pieces.join(" | ");
}

function integers(most: u64, less: i64): string {
  const small: u32 = 4294967295;
  const known = format("{} {:x} {:>5} {:?} {}", most, most, less, most, small);
  return `${known} | ${format(["{", "} {:", "#x} {:", "e}"].join(""), most, most, less)}`;
}

export function run(): string {
  const out = new StringBuilder();
  formatTo(out, "{}-{}", 1, "two");
  formatTo(out, "!");
  return [
    format("{name} has {} items", 3, { name: "Ana" }),
    format("{} {1} {0} {} {{}} {{{}}}", "a", "b", "c"),
    out.toString(),
    `${format("{} {} {} {}", true, 12n, null, undefined)} ${format("{}", new Point(1, 2))} ${format("")}`,
    shown(["{:5}", "{:<5}", "{:^5}", "{:>5}", "{:*^6}", "{:05}", "{:+}", "{:+05}", "{:😀>4}"], 42),
    shown(["{:.2}", "{:8.3}", "{:08.2}", "{:+.0}", "{:e}", "{:.1e}"], -1234.5678),
    shown(["{:x}", "{:X}", "{:o}", "{:b}", "{:#x}", "{:#010b}", "{:#06X}"], 171),
    shown(["{:x}", "{:#x}", "{:e}"], -255),
    `${format("{:x} {:.2} {:>4}", 2n ** 70n, 7n, -3n)} ${format("{:x}", 9007199254740993n)}`,
    `[${format("{:6}", "año")}] [${format("{:>6}", "año")}] [${format("{:-^7.2}", "año")}] [${format("{:5}", true)}]`,
    `${format("{:05}", NaN)} ${format("{:.1}", Infinity)}`,
    format("{:?} {:?} {:?} {:?}", 'a "b"\n', 1.5, 2n, null),
    format("{:?} {:?} {:?}", { name: "Ana", at: new Point(1, 2) }, { a: "x" }, {}),
    format(["{", "name}"].join(""), { tags: ["x", "y"], name: "Ana" }),
    lists(),
    integers(18446744073709551615, -5),
    thrown(() => format(["{", "}"].join(""))),
    thrown(() => format(["{", "3}"].join(""), 1)),
    thrown(() => format(["{", "name}"].join(""), { other: 1 })),
    thrown(() => format(["{", "name}"].join(""), 1)),
    thrown(() => format(["a {", "b"].join(""))),
    thrown(() => format(["a ", "} b"].join(""))),
    thrown(() => format(["{:", "q}"].join(""), 1)),
    thrown(() => format(["{:", ".}"].join(""), 1)),
    thrown(() => format(["{:", "x}"].join(""), "a")),
  ].join("\n");
}
