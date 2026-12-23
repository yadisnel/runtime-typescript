import { format, formatTo, StringBuilder } from "rt:text";
import * as text from "rt:text";

class Point {
  constructor(readonly x: number, readonly y: number) {}

  toString(): string {
    return `(${this.x}, ${this.y})`;
  }
}

/** Its text is not that of a template literal, which asks `valueOf` first for a number. */
class Loud {
  constructor(private readonly log: string[], private readonly name: string) {}

  toString(): string {
    this.log.push(`text of ${this.name}`);
    return this.name;
  }
}

const kept: string[] = [];
const ROW = "{:<4}|{:>4}";

function made(log: string[], name: string): Loud {
  log.push(`made ${name}`);
  return new Loud(log, name);
}

/** What the text keeps dies with this call. */
function keep(line: string): void {
  const words = line.split(" ");
  kept.push(format("{}", words[0]), format("{1}-{0}", words[0], words[1]));
}

function thrown(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof SyntaxError ? `${error.code}` : "another error";
  }
}

/** The text of a template that is read when it runs. */
function read(template: string[], value: number): string {
  return format(template.join(""), value);
}

export function run(): string {
  const log: string[] = [];
  const out = new StringBuilder();
  const long: i64 = 9007199254740993;
  const either: string | number = log.length === 0 ? 7 : "seven";
  formatTo(out, "{{{}}} {:03} {0}", 1, 2);
  text.formatTo(out, "!");
  keep("one two");
  keep("three four");
  return [
    format("{name} has {} items", 3, { name: "Ana" }),
    format("{} {1} {0} {} {{}} {{{}}}", "a", "b", "c"),
    out.toString(),
    format("{} {} {} {} {} {}", true, 12n, null, undefined, -0, long),
    format("{} {:>8} {:?}", new Point(1, 2), new Point(3, 4), { at: new Point(5, 6) }),
    `[${format("")}] [${format("only text")}] [${format(ROW, "ab", 1.5)}] [${text.format(`{:^5}`, either)}]`,
    format("{1} {0} {0}", made(log, "a"), made(log, "b")),
    log.join(", "),
    `${format("{:x}", -255)} ${read(["{:", "x}"], -255)} ${format("{:+.2}", 1.005)} ${read(["{:", "+.2}"], 1.005)}`,
    kept.join(" "),
    thrown(() => format("{:x}", either === 7 ? "a" : 1)),
  ].join("\n");
}
