// @environment
// Initializers that throw, and those that run between two fields.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function fail(_value: unknown, context: ClassFieldDecoratorContext): (value: number) => number {
  return (value) => { if (value < 0) throw new RangeError(`bad ${String(context.name)}`); return value; };
}
function counter<T>(_value: unknown, context: ClassFieldDecoratorContext<T, number>): void { context.addInitializer(function (): void { say("after", context.access.get(this)); }); }
class Point {
  @fail @counter x: number = 1;
  @counter y = this.x + 1;
  constructor(x: number) { this.x = x; say("body", this.y); }
}
say(new Point(5).x);
class Bad { @fail x = -1; }
try { new Bad(); } catch (error) { say(error instanceof RangeError ? error.message : "other"); }
export function run(): string { return lines.join("\n"); }
