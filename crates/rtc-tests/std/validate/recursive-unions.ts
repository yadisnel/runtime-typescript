import { json } from "rt:json";
import { is, tryValidate } from "rt:validate";

// A union whose members hold values of the same union: the time to check a value goes with its size, and not with a
// power of its depth.

interface Plain {
  next: Node | null;
  a: number;
}

interface Other {
  next: Node | null;
  b: number;
}

type Node = Plain | Other;

interface Sum {
  left: Tree | null;
  op: "add";
}

interface Product {
  left: Tree | null;
  op: "mul";
}

type Tree = Sum | Product;

/** No property tells its members apart, and the one that does not end comes first. */
type Loose = { next?: Loose; a: string } | { next?: Loose; b: string };

/** The literal comes after the property that does not end. */
type Told = { next?: Told; kind: "a" } | { next?: Told; kind: "b" };

/** The text of a value with `depth` levels, the ends of which are `end`. */
function nested(start: string, end: string, depth: number): string {
  return `${start.repeat(depth)}null${end.repeat(depth)}`;
}

const nodes = (depth: number, name: string): string => nested('{"next":', `,"${name}":1}`, depth);
const trees = (depth: number, op: string): string => nested('{"left":', `,"op":"${op}"}`, depth);

function checked<T>(text: string): string {
  const result = tryValidate<T>(JSON.parse(text));
  return result.ok ? "ok" : result.error.issues.map((issue) => `${issue.path.length} ${issue.code}`).join();
}

function read<T>(text: string): string {
  try {
    json.parse<T>(text);
    return "ok";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code}` : "?";
  }
}

export function run(): string {
  const lines: string[] = [];
  for (const name of ["a", "b"]) {
    lines.push(checked<Node>(nodes(8, name)), read<Node>(nodes(8, name)));
  }
  for (const op of ["add", "mul"]) {
    lines.push(checked<Tree>(trees(60, op)), read<Tree>(trees(60, op)));
  }
  // None of the members, which only the last level says.
  lines.push(checked<Tree>(trees(2, "div")), checked<Node>(nodes(60, "c")), read<Node>(nodes(60, "c")));
  const many = `[${Array.from({ length: 5_000 }, () => nodes(3, "a")).join()}]`;
  lines.push(checked<Node[]>(many), read<Node[]>(many));
  for (const kind of ["a", "b"]) {
    const told = JSON.parse(nested('{"next":', `,"kind":"${kind}"}`, 60).replace("null", `{"kind":"${kind}"}`));
    const made = tryValidate<Told>(told);
    lines.push(`${is<Told>(told)} ${made.ok && made.value.next?.next?.kind}`);
  }
  // Each of the lists has less than what one of its values would take alone, many times.
  const loose = (depth: number, end: string): string =>
    nested('{"next":', ',"b":""}', depth).replace("null", end);
  const looses = (count: number, depth: number, end: string): unknown =>
    JSON.parse(`[${Array.from({ length: count }, () => loose(depth, end)).join()}]`);
  lines.push(
    `${is<Loose>(JSON.parse(loose(8, '{"b":""}')))} ${is<Loose>(JSON.parse(loose(60, "{}")))}`,
    `${is<Loose[]>(looses(3_000, 3, '{"b":""}'))} ${is<Loose[]>(looses(300, 18, '{"b":""}'))}`,
    checked<Loose[]>(`[${loose(2, "{}")}]`),
  );
  return lines.join("\n");
}
