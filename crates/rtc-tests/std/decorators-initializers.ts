// @environment
// `addInitializer` and `access`, and the error of a call that comes late.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
const seen: string[] = [];
let kept: ((initializer: (this: Local) => void) => void) | undefined;
function registered(value: undefined, context: ClassFieldDecoratorContext<Local, string>): void {
  void value;
  const { access, name } = context;
  kept = (initializer) => { context.addInitializer(initializer); };
  context.addInitializer(function (this: Local): void {
    seen.push(`${String(name)}=${access.get(this)} ${access.has(this)}`);
    access.set(this, "changed");
  });
}
class Local {
  @registered readonly text: string = "first";
  @registered other = "second";
}
const one = new Local();
say(one.text, one.other, seen.join("|"));
try { kept?.(() => {}); } catch (error) { say(error instanceof TypeError ? error.message : "other"); }
function make(tag: string): string {
  function mark(value: () => string, _context: ClassMethodDecoratorContext): () => string { return () => value() + tag; }
  class Inner { @mark static name1(): string { return "inner"; } }
  return Inner.name1();
}
say(make("1"), make("2"));
export function run(): string { return lines.join("\n"); }
