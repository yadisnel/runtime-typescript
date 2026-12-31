// `typeof` of a method that the runtime or the library has, which evaluates the object.
let made = 0;

function promised(): Promise<number> {
  made += 1;
  return Promise.resolve(made);
}

function of<T extends string | number[]>(value: T): string {
  return typeof value.slice;
}

export function run(): string {
  const promise = promised();
  const list = [1, 2];
  const text = "abc";
  const pair: [number, string] = [1, "a"];
  const sizes = new Map<string, number>();
  const names = new Set<string>();
  const add = (a: number, b: number): number => a + b;
  return [
    typeof promise.then,
    typeof promise.catch,
    typeof promise.finally,
    typeof promised().then,
    made,
    typeof list.slice,
    typeof list.length,
    typeof list["map"],
    typeof text.at === "function",
    typeof text.at !== "function",
    typeof pair.slice,
    typeof made.toFixed,
    typeof 5n.toString,
    typeof Symbol.iterator.toString,
    typeof sizes.get,
    typeof sizes.size,
    typeof names.has,
    typeof add.call,
    typeof { a: 1 }.toString,
    typeof Array.from,
    typeof JSON.parse,
    typeof Math.max,
    typeof Math.PI,
    of("a"),
    of([1]),
  ].join();
}
