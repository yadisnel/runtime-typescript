import { type Custom, custom, type Pattern, tryValidate, type Trim, validate } from "rt:validate";

// The refinements that a program declares.

interface Range {
  from: number;
  to: number;
}

type Even = i32 & Custom<"even">;

function issues<T>(value: unknown): string {
  const result = tryValidate<T>(value);
  if (result.ok) {
    return "ok";
  }
  return result.error.issues.map((i) => `${i.path} ${i.code} ${i.params.expected} ${i.message}`).join(", ");
}

export function run(): string {
  const lines: string[] = [];
  try {
    validate<Even>(2);
  } catch (error) {
    lines.push(error instanceof Error ? `${error.code}: ${error.message}` : "?");
  }
  const even = custom<i32>("even", (n) => (n % 2 === 0 ? null : `${n} is odd`));
  custom<Range>("ordered", (range) => (range.from <= range.to ? null : ""));
  custom<string>("short", (text) => (text.length < 3 ? null : `${text} is long`));
  lines.push(even.name, `${even.check(3)}`);
  lines.push(issues<Even>(2), issues<Even>(3), issues<Even>("a"), issues<Even[]>([1, 2, 5]));
  lines.push(issues<Range & Custom<"ordered">>(JSON.parse('{"from":1,"to":2}')));
  lines.push(issues<Range & Custom<"ordered">>(JSON.parse('{"from":3,"to":2}')));
  lines.push(issues<Range & Custom<"ordered">>(JSON.parse('{"from":3}')));
  lines.push(issues<string & Trim & Custom<"short">>("  ab  "), issues<string & Custom<"short">>(" ab "));
  lines.push(issues<number & Custom<"short">>(1));
  lines.push(`${validate<Range & Custom<"ordered">>(JSON.parse('{"from":1,"to":2}')).to}`);
  custom<string>("low", (text) => (text === text.toLowerCase() ? null : `${text} is not low`));
  type Name = string & Pattern<"^a">;
  type Both = string & Custom<"short"> & Custom<"low">;
  lines.push(issues<Name & Pattern<"b$">>("CDE"), issues<Name & Pattern<"b$">>("ab"));
  lines.push(issues<Both>("CDE"), issues<Both>("CD"), issues<Both>("cd"));
  return lines.join("\n");
}
