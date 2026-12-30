// The forms of FR-010 of 009: patterns, spread, optional chains, logical assignment, tagged templates and objects where
// a primitive is asked for.
const log: string[] = [];
function note<T>(name: string, value: T): T {
  log.push(name);
  return value;
}
interface Point { x: number; y?: number; label: string }
class Box {
  value: number | undefined = undefined;
  text: string | null = null;
  flag = false;
  inner: Box | undefined;
  list: number[] = [];
  get twice(): number { log.push("get"); return (this.value ?? 1) * 2; }
  set twice(to: number) { log.push("set"); this.value = to; }
  read(add = this.value ?? 5, ...rest: number[]): string { return `${add}/${rest.length}`; }
}
function box(b: Box): Box { log.push("box"); return b; }
function params({ x, y = x * 2, label: name }: Point, [a, , b = a, ...others]: number[], z = x + (b ?? 0)): string {
  return `${x} ${y} ${name} ${a} ${b} ${others} ${z}`;
}
function tag(strings: TemplateStringsArray, ...values: (string | number)[]): string {
  return strings.raw.join("|") + "~" + strings.join("|") + "~" + values.join(",") + Object.isFrozen(strings);
}
const seen: TemplateStringsArray[] = [];
function same(strings: TemplateStringsArray): boolean {
  seen.push(strings);
  return seen.length > 1 && seen[0] === strings;
}
class Money {
  constructor(readonly cents: number) {}
  [Symbol.toPrimitive](hint: string): string | number {
    return hint === "number" ? this.cents : `${hint}:${this.cents}`;
  }
}
class Named {
  toString(): string { return "named"; }
}
class Amount {
  valueOf(): number { return 7; }
  toString(): string { return "seven"; }
}
interface Size {
  width?: number;
  height?: number;
}

/** An interface that a value of any kind fits. */
interface Shown extends Size {
  toString(): string;
}

function sized(size: Size): Size {
  return { height: 1, ...size };
}

export function run(): string {
  const out: string[] = [];
  out.push(params({ x: 1, label: "p" }, [3, 4, 5, 6, 7]));
  out.push(params({ x: 1, y: 0, label: "q" }, [3]!, 9));
  // Assignment patterns, with defaults evaluated only when needed and in order.
  let a = 1;
  let b = 2;
  [a, b] = [b, a];
  const holder = { left: 0, right: "" };
  ({ x: holder.left, label: holder.right = note("no", "unused") } = { x: 4, label: "l" });
  out.push(`${a} ${b} ${holder.left} ${holder.right}`);
  const { x, ...others } = { x: 1, y: 2, z: "three" };
  out.push(`${x} ${others.y} ${others.z} ${Object.keys(others)}`);
  const { deep: { list: [first = 8, second = note("second", 9)] = [] } = {} }: { deep?: { list?: number[] } } = { deep: { list: [1] } };
  out.push(`${first} ${second}`);
  const lists: { names?: string[]; sizes?: readonly number[] }[] = [{ names: ["x", "y"], sizes: [1] }, {}];
  for (const { names = [], sizes = [] } of lists) {
    names.push("z");
    out.push(`${names.flatMap((name) => [name, name])} ${sizes.map((size) => size + 1)} ${sizes.length}`);
  }
  let total = 0;
  for (const [key, { n = 10 }] of [["a", { n: 1 }], ["b", {}]] as [string, { n?: number }][]) total += n + key.length;
  out.push(`${total}`);
  // Spread.
  const base = { p: 1, q: 2 };
  const joined = { ...base, q: 3, ...{ r: 4 } };
  out.push(`${joined.p}${joined.q}${joined.r} ${[...[1, 2], 3, ...new Set([4, 5]), ..."hé"]}`);
  out.push(`${Math.max(...[1, 5, 3])}`);
  // Optional chains and logical assignment.
  const b1 = new Box();
  out.push(`${b1.inner?.list[0]} ${b1.inner?.read()} ${b1.inner?.inner?.text?.length ?? "none"}`);
  b1.inner = new Box();
  b1.inner.list = [3];
  out.push(`${b1.inner?.list[0]} ${b1.inner?.read?.(1, 2, 3)} ${b1?.["flag"]}`);
  box(b1).value ??= note("first", 6);
  box(b1).value ??= note("never", 7);
  box(b1).text ??= "t";
  box(b1).text &&= b1.text + "!";
  box(b1).flag ||= note("flag", true);
  box(b1).flag ||= note("never", true);
  box(b1).twice ||= 3;
  b1.list[b1.list.length] ??= 4;
  out.push(`${b1.value} ${b1.text} ${b1.flag} ${b1.list} ${b1.read(undefined, 1)}`);
  // Spreads of an interface that any value fits.
  const behind: Shown[] = [{ width: 4 }, "text", 5, true, Symbol.iterator, 6n];
  out.push(behind.map((given) => ({ height: 1, ...given })).map(({ width, height }) => `${width} ${height}`).join());
  // Templates.
  out.push(tag`a${1}\n${"b"}c`);
  const twice = [0, 1].map(() => same`fixed`.toString());
  out.push(`${twice}`);
  // Objects where a primitive is asked for.
  const money = new Money(5);
  const amount = new Amount();
  const date = new Date(0);
  out.push(`${money} ${+money} ${money + ""} ${money > new Money(4)} ${+money * 2}`);
  out.push(`${new Named()} ${new Named() + "!"} ${amount} ${amount + ""} ${+amount - 1} ${amount < new Amount()}`);
  out.push(`${(date + "").slice(0, 3)} ${+date}`);
  out.push(log.join());
  return out.join("\n");
}
