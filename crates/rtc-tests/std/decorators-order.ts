// @environment
// The order in which decorators are evaluated, applied and run what they leave for later.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function note<This, V>(name: string): (value: V, context: { readonly kind: string; readonly name: string | symbol; readonly static: boolean; readonly private: boolean; addInitializer(initializer: (this: This) => void): void }) => void {
  say(`eval ${name}`);
  return (value, context) => {
    say(`apply ${name} ${context.kind} ${String(context.name)} ${typeof value} ${context.static} ${context.private}`);
    context.addInitializer(() => { say(`later ${name}`); });
  };
}
function whole<T extends abstract new (...args: never[]) => unknown>(target: T, context: ClassDecoratorContext<T>): T {
  say(`class ${context.kind} ${String(context.name)}`);
  context.addInitializer(() => { say("class later"); });
  return target;
}
function shown(text: string, value: number): number { say(text); return value; }
@whole
class C {
  @note<typeof C, undefined>("sf") static s = shown("static s", 1);
  plain = shown("plain", 0);
  @note<C, undefined>("f1") a = shown("field a", 1);
  @note<C, (this: C) => void>("m") m(): void { say("m", this.a); }
  @note<C, undefined>("fx") b = shown("field b", 2);
  @note<typeof C, () => void>("sm") static sm(): string { return "sm"; }
  @note<C, () => number>("g") get g(): number { return this.b + 1; }
  @note<C, (value: number) => void>("st") set h(value: number) { this.b = value; }
  @note<C, ClassAccessorDecoratorTarget<C, number>>("ac") accessor q = shown("acc q", 3);
  @note<C, () => number>("pm") #p(): number { return this.q; }
  @note<C, undefined>("pf") #f = shown("private f", 7);
  constructor() { say("ctor", this.#p(), this.#f); }
}
const c = new C();
c.m(); c.h = 10; say(c.g, C.s, C.sm(), c.q, c.plain);
export function run(): string { return lines.join("\n"); }
