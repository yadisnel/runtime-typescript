// Functions with overloads as values: a local one with a capture, a callback, a binding, `call`, `apply` and `bind`.
type Shown = string | number | boolean | undefined;
const lines: string[] = [];

function show(...values: Shown[]): void {
  lines.push(values.map((value) => `${value}`).join(" "));
}

interface Parse {
  (text: string): number;
  (value: number): string;
}

function parse(text: string): number;
function parse(value: number): string;
function parse(value: string | number): number | string {
  return typeof value === "string" ? value.length : `<${value}>`;
}

function made(prefix: string): Parse {
  function inner(text: string): number;
  function inner(value: number): string;
  function inner(value: string | number): number | string {
    return typeof value === "string" ? prefix.length + value.length : prefix + value;
  }
  show(inner("ab") + 1, inner(3).length);
  return inner;
}

function counted(): number;
function counted(step: number): number;
function counted(step = 1): number {
  return step * 10;
}
export function run(): string {
  const given: Parse = parse;
  show(given("abc") + 1, given(5).length);
  const local = made("p-");
  show(local("abcd") * 2, local(12).length);

  const toText: (value: number) => string = parse;
  show(toText(9).length, [1, 22].map(toText).join());
  show(["a", "bcd"].map((text) => parse(text) + 0).join());
  show(parse.call(undefined, 4).length, parse.apply(undefined, [77]).length);
  const bound = parse.bind(undefined);
  show(bound(1).length);

  show(counted(), counted(2), [0].map(() => counted()).join());
  return lines.join(" | ");
}
