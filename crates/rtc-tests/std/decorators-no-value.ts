// @environment
// Decorated fields without an initial value.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function seen(_value: unknown, context: DecoratorContext): void { say("seen", context.kind, context.name); }
class Late {
  @seen name: string | undefined;
  @seen count!: number;
  @seen declared: number;
  constructor(n: number) { this.declared = n; }
}
const late = new Late(4);
late.count = 9; say(late.name, late.declared, late.count);
export function run(): string { return lines.join("\n"); }
