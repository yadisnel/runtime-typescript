// @environment
// Getters, setters, fields and `accessor` members that their decorators change.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function twice<This>(value: (this: This, n: number) => number, _context: ClassMethodDecoratorContext<This, (this: This, n: number) => number>): (this: This, n: number) => number {
  return function (this: This, n: number): number { return value.call(this, value.call(this, n)); };
}
function plusOne<This>(value: (this: This) => number, _context: ClassGetterDecoratorContext<This, number>): (this: This) => number {
  return function (this: This): number { return value.call(this) + 1; };
}
function clamped<This>(value: (this: This, v: number) => void, _context: ClassSetterDecoratorContext<This, number>): (this: This, v: number) => void {
  return function (this: This, v: number): void { value.call(this, v > 5 ? 5 : v); };
}
function add(n: number) {
  return function <This>(_value: undefined, _context: ClassFieldDecoratorContext<This, number>): (this: This, first: number) => number {
    return function (this: This, first: number): number { say("add", n, "to", first); return first + n; };
  };
}
class Base { label(): string { return "base"; } step(n: number): number { return n + 1; } }
class Derived extends Base {
  #held = 1;
  @add(1) @add(10) x = 100;
  @add(5) static y = 1;
  @twice override step(n: number): number { return super.step(n) * 2 + this.#held; }
  @plusOne get held(): number { return this.#held; }
  @clamped set held(v: number) { this.#held = v; }
  @twice static triple(n: number): number { return n * 3; }
  @twice #hidden(n: number): number { return n - 1; }
  hide(n: number): number { return this.#hidden(n); }
}
class Last extends Derived { override step(n: number): number { return super.step(n) + 1000; } }
const d = new Derived();
say(d.x, Derived.y, d.step(1), Derived.triple(2), d.hide(10));
d.held = 9; say(d.held, new Last().step(1), d.label());
export function run(): string { return lines.join("\n"); }
