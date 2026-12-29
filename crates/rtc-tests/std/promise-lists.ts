// The tuple of `Promise.all` given as an array, and an empty literal through a generic function.

function same<T>(value: T): T {
  return value;
}

function total<K>(entries: Iterable<readonly [K, number]>): number {
  let sum = 0;
  for (const [, value] of entries) {
    sum += value;
  }
  return sum;
}

export async function run(): Promise<string> {
  const list: number[] = await Promise.all([Promise.resolve(1), 2]);
  list.push(3);
  const settled: PromiseSettledResult<number>[] = await Promise.allSettled([Promise.resolve(4)]);
  const texts: string[] = same([]);
  texts.push("a");
  const map = new Map(list.map((value) => [`${value}`, value * 2]));
  const pairs = total(list.map((value) => [`${value}`, value]));
  return `${list.join()} ${settled.length} ${texts.join()} ${[...map].join(";")} ${pairs}`;
}
