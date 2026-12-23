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
