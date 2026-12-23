// The members of `Promise` that take many promises give the type of each one.
declare const count: Promise<number>;
declare const text: Promise<string>;
declare const list: Promise<number>[];
declare const mixed: (number | Promise<string>)[];
declare const group: Set<Promise<boolean>>;

const pair: Promise<[number, string]> = Promise.all([count, text]);
const plain: Promise<[number, string, boolean]> = Promise.all([count, text, true]);
const numbers: Promise<number[]> = Promise.all(list);
const either: Promise<(number | string)[]> = Promise.all(mixed);
const flags: Promise<boolean[]> = Promise.all(group);
const none: Promise<[]> = Promise.all([]);

const wrongPair: Promise<[string, string]> = Promise.all([count, text]);
const wrongList: Promise<string[]> = Promise.all(list);
const wrongGroup: Promise<number[]> = Promise.all(group);

const first: Promise<number | string> = Promise.race([count, text]);
const wrongFirst: Promise<number> = Promise.race([count, text]);
const some: Promise<number> = Promise.any(list);
const wrongSome: Promise<string> = Promise.any(list);

export async function read(): Promise<string> {
  const [number, word] = await Promise.all([count, text]);
  const wrong: string = number;
  const [one, two] = await Promise.allSettled([count, text]);
  if (one.status === "fulfilled") {
    const value: number = one.value;
    const other: string = one.value;
    return String(value) + other + word + wrong;
  }
  const results = await Promise.allSettled(list);
  for (const result of results) {
    if (result.status === "fulfilled") {
      const kept: string = result.value;
      return kept;
    }
  }
  return two.status;
}

const resolved: Promise<number> = Promise.resolve(1);
const followed: Promise<number> = Promise.resolve(count);
const wrongResolved: Promise<string> = Promise.resolve(count);
const empty: Promise<void> = Promise.resolve();

export { pair, plain, numbers, either, flags, none, wrongPair, wrongList, wrongGroup, first, wrongFirst };
export { some, wrongSome, resolved, followed, wrongResolved, empty };
