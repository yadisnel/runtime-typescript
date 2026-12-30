// The type of a collection made without a value that tells it, as the official library declares it. An `any`
// would go to the `number` of each line below without an error.

const set = new Set();
const ofNull = new Set(null);
const ofNothing = new Set([]);
const mapOfNothing = new Map([]);
const weakSet = new WeakSet();
const promise = new Promise((resolve) => resolve(1));
const given: Set<number> = new Set();

set.add(1);
set.add("one");
given.add(1);
weakSet.add({});

export async function shown(): Promise<void> {
  for (const value of set) {
    const wrong: number = value;
  }
  for (const value of ofNull) {
    const wrong: number = value;
  }
  for (const value of ofNothing) {
    const right: number = value;
  }
  for (const [key, value] of mapOfNothing) {
    const wrong: number = key;
    const other: number = value;
  }
  const wrong: number = await promise;
  given.add("one");
  weakSet.add(1);
}
