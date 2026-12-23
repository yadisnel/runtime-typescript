class Pair<A, B> {
  constructor(
    readonly a: A,
    readonly b: B,
  ) {}
}
class Box<T, U = string> {
  value: T | U | null = null;
}
class Plain {
  size = 1;
}
class Child extends Pair<string, number> {}
function pick<A, B>(a: A, _b: B): A {
  return a;
}
function plain(n: number): number {
  return n;
}
declare function many<T>(a: T): T;
declare function many<T, U, V>(a: T, b: U, c: V): T;
interface Tools {
  first<T, U>(a: T, b: U): T;
}
declare const tools: Tools;

export const right = new Pair<string, number>("a", 1);
export const fewer = new Pair<string>("a", 1);
export const more = new Pair<string, number, boolean>("a", 1);
export const inferred = new Pair("a", 1);
export const short = new Box<number>();
export const both = new Box<number, boolean>();
export const over = new Box<number, boolean, string>();
export const none = new Plain<string>();
export const child = new Child<string>("a", 1);
export const map = new Map<string>();
export const mapMore = new Map<string, number, boolean>();
export const set = new Set<string, number>();
export const list = new Array<string, number>();
export const promise = new Promise<string, Error>((resolve) => resolve("a"));
export const weak = new WeakMap<object>();
export const error = new Error<string>("a");
export const date = new Date<string>();
export const called = pick<string>("a", 1);
export const calledMore = pick<string, number, boolean>("a", 1);
export const calledPlain = plain<number>(1);
export const calledMany = many<string, number>("a");
export const method = tools.first<string>("a", 1);
export const mapped = [1].map<string, number>((n) => `${n}`);
export const field: number = new Pair<number>(1, "a").a;

// The count is the only error of its call.
class Limited<K extends string, V> {
  constructor(
    readonly key: K,
    readonly read: (key: K) => V,
  ) {}
}
export const limited = new Limited<number>(1, (key) => key);
export const wrongValue = new Pair<string>(1, 2);
export const wrongArgument = pick<string>(1, 2);
export const wrongPlain = plain<string>("a");
export const missing = pick<string>("a");
export const empty = new Pair<string>();
export const spread = pick<string>(...(["a", 1] as const));
// It gives what its signature returns.
export const result: number = pick<string>("a", 1);
export const property: number = new Pair<string>("a", 1).a;
export const plainResult: string = plain<string>(1);
// A function whose parameter takes its type from the signature.
declare function each<T, U>(list: T[], f: (item: T) => U): U[];
export const shown = each<number>([1], (item) => item.toFixed());
