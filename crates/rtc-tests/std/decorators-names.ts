// @environment
// Decorated class expressions and abstract classes, and the names they have.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function seen(_value: unknown, context: DecoratorContext): void { say("seen", context.kind, context.name); }
const Named = @seen class { @seen value = 1; };
const Own = @seen class Inner { @seen value = 2; };
say(new Named().value, Named.name, new Own().value, Own.name);
abstract class Shape {
  @seen abstractless(): string { return this.kind(); }
  abstract kind(): string;
}
class Round extends Shape { @seen kind(): string { return "round"; } }
say(new Round().abstractless());
export function run(): string { return lines.join("\n"); }
