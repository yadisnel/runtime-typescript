// A text joined with a value that may be missing, whatever type says that it is a text.

enum Mark {
  On = "on",
  Off = "off",
}
interface Named {
  name?: string;
  size?: number | null;
}
type Part = { kind: "a"; name?: string } | { kind: "b"; width: number };

const mark = (is: boolean, one: Named): string => (is ? "h" : "-") + one.name;
const part = (one: Part): string => ("name" in one ? "n" : "-") + ("name" in one ? one.name : "");
const after = (one: Named, side: "l" | "r"): string => one.size + side;
const ofEnum = (one: Mark, value: undefined | null | bigint): string => one + value;
const ofParam = <T extends string>(one: T, value: boolean | undefined): string => one + value;
const ofTemplate = (one: `a${number}` | "z", value: number[] | null): string => value + one;

export function run(): string {
  const lines: string[] = [mark(true, {}), mark(false, { name: "x" })];
  lines.push(part({ kind: "a" }), part({ kind: "a", name: "y" }), part({ kind: "b", width: 1 }));
  lines.push(after({}, "l"), after({ size: null }, "r"), after({ size: 1.5 }, "r"));
  lines.push(ofEnum(Mark.On, undefined), ofEnum(Mark.Off, null), ofEnum(Mark.Off, 12n));
  lines.push(
    ofParam("t", undefined),
    ofParam("t", true),
    ofTemplate("a1", null),
    ofTemplate("z", [1, 2]),
  );
  let text: "s" | string = "s";
  const more: Named = {};
  text += more.name;
  text += more.size;
  lines.push(text);
  return lines.join("\n");
}
