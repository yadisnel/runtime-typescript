// @environment
// Decorated predicates, async methods, generators and methods with every kind of parameter.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function seen(_value: unknown, context: DecoratorContext): void { say("seen", context.kind, context.name); }
class Guard {
  @seen isText(value: unknown): value is string { return typeof value === "string"; }
  @seen async later(n: number): Promise<number> { return n + 1; }
  @seen *steps(n: number): Generator<number> { for (let i = 0; i < n; i++) yield i; }
  @seen optional(a: number, b?: number, c = 7): string { return `${a} ${b} ${c}`; }
  @seen rest(...all: string[]): number { return all.length; }
}
const guard = new Guard();
const value: unknown = "text";
if (guard.isText(value)) say(value.length);
say([...guard.steps(3)].join(","), guard.optional(1), guard.optional(1, 2, 3), guard.rest("a", "b"));
export function run(): string { return lines.join("\n"); }
